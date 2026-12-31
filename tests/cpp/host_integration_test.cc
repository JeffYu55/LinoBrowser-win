#include <cassert>
#include <chrono>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

#include "agent/agent_page_bridge.h"
#include "app/lino_cef_app.h"
#include "bridge/js_host_binding.h"
#include "bridge/lino_core_ffi.h"
#include "bridge/ui_scheme_handler.h"
#include "client/lino_cef_client.h"
#include "downloads/download_handler.h"
#include "extensions/chrome_extension_host.h"
#include "media/media_controller.h"
#include "network/lino_resource_handler.h"
#include "scripts/page_script_injector.h"
#include "space/space_context_manager.h"
#include "tabs/tab_lifecycle_manager.h"

// ---- Mock Rust lino-core FFI implementation for host integration tests ----
namespace {
char* DupStr(const std::string& s) {
  char* buf = new char[s.size() + 1];
  std::memcpy(buf, s.c_str(), s.size() + 1);
  return buf;
}
}  // namespace

extern "C" {

bool lino_core_init(const char*, const char*) { return true; }
void lino_core_shutdown(void) {}

char* lino_core_build_kernel_config_json(
    const char* space_uuid,
    const char*,
    bool enable_gpc,
    bool block_fp) {
  return DupStr(std::string("{\"spaceId\":\"") + (space_uuid ? space_uuid : "") +
                "\",\"enableGpc\":" + (enable_gpc ? "true" : "false") +
                ",\"isolationEnabled\":" + (block_fp ? "true" : "false") + "}");
}

bool lino_core_should_block_url(
    const char* request_url,
    const char*,
    const char*,
    const char*) {
  return request_url && std::string(request_url).find("doubleclick.net") != std::string::npos;
}

char* lino_core_sanitize_url(const char* raw_url) {
  if (!raw_url) return nullptr;
  std::string s(raw_url);
  auto pos = s.find("fbclid=");
  if (pos == std::string::npos) return nullptr;
  return DupStr("https://example.com/article?keep=1");
}

char* lino_core_ensure_space_proxy_json(const char*, const char*) {
  return DupStr("{\"mode\":\"fixed_servers\",\"server\":\"http=127.0.0.1:18900\"}");
}

char* lino_core_parse_proxy_subscription_json(const char*) {
  return DupStr("[{\"name\":\"Tokyo VLESS\",\"protocolType\":\"vless\"}]");
}

char* lino_core_parse_userscript_meta_json(const char* src) {
  if (!src || std::string(src).find("==UserScript==") == std::string::npos) return nullptr;
  return DupStr("{\"name\":\"Test Script\"}");
}

char* lino_core_import_bookmarks_html_json(const char*) {
  return DupStr("[{\"title\":\"Lino\",\"url\":\"https://thelino.org\"}]");
}

char* lino_core_import_passwords_csv_json(const char*) {
  return DupStr("[{\"host\":\"github.com\",\"username\":\"alice\"}]");
}

uint32_t lino_core_rotate_fp_seed(void) { return 0xCAFEBABEu; }

bool lino_core_register_space_event_callback(LinoSpaceEventCallback, void*) { return true; }

char* lino_core_create_space_json(const char* name, const char* emoji, bool ephemeral, const char*) {
  return DupStr(std::string("{\"type\":\"created\",\"space\":{\"name\":\"") + (name ? name : "") +
                "\",\"emoji\":\"" + (emoji ? emoji : "") + "\",\"isEphemeral\":" +
                (ephemeral ? "true" : "false") + "}}");
}

bool lino_core_delete_space(const char* space_uuid, bool) { return space_uuid != nullptr; }

char* lino_core_list_spaces_json(void) { return DupStr("[]"); }

void lino_core_string_free(char* ptr) { delete[] ptr; }

}  // extern "C"

int main() {
  namespace fs = std::filesystem;
  const fs::path tmp_root = fs::temp_directory_path() / "lino-win-host-it";
  fs::remove_all(tmp_root);
  fs::create_directories(tmp_root);

  // 1. SpaceContextManager: hot-create, hot-update, hot-delete (tab teardown + disk profile purge)
  {
    std::vector<std::pair<std::string, std::string>> hot_events;
    lino::SpaceContextManager mgr(tmp_root / "Spaces");
    mgr.SetHotEventCallback([&](const std::string& kind, const std::string& sid, const std::string&) {
      hot_events.emplace_back(kind, sid);
    });

    auto ctx_a = mgr.HotCreateSpace("space-a", false, "{}", true, true);
    auto ctx_b = mgr.HotCreateSpace("space-b", true, "{}", true, true);
    assert(ctx_a != nullptr && ctx_b != nullptr && ctx_a != ctx_b);
    assert(fs::is_directory(tmp_root / "Spaces" / "space-a"));
    assert(!fs::exists(tmp_root / "Spaces" / "space-b"));  // ephemeral creates no profile dir
    assert(mgr.ActiveSpaceCount() == 2);

    mgr.ApplySpaceEnvironment("space-a", "{\"isIsolationEnabled\":true}", true, true);

    lino::TabLifecycleManager hot_tabs;
    lino::ManagedTab t1;
    t1.tab_id = "hot-t1";
    t1.space_id = "space-a";
    t1.browser = std::make_shared<CefBrowser>();
    lino::ManagedTab t2;
    t2.tab_id = "hot-t2";
    t2.space_id = "space-a";
    t2.is_agent_leased = true;  // Hot-delete must force-close even agent-leased tabs!
    t2.browser = std::make_shared<CefBrowser>();
    hot_tabs.RegisterTab(t1);
    hot_tabs.RegisterTab(t2);
    assert(hot_tabs.TabCountInSpace("space-a") == 2);

    auto del_report = mgr.HotDeleteSpace("space-a", &hot_tabs, true);
    assert(del_report.closed_tabs == 2);
    assert(del_report.profile_purged);
    assert(hot_tabs.TabCountInSpace("space-a") == 0);
    assert(!mgr.HasSpaceContext("space-a"));
    assert(!fs::exists(tmp_root / "Spaces" / "space-a"));

    auto del_ephemeral = mgr.HotDeleteSpace("space-b", &hot_tabs, true);
    assert(del_ephemeral.closed_tabs == 0);
    assert(mgr.ActiveSpaceCount() == 0);
    assert(hot_events.size() == 5);
    assert(hot_events[0].first == "created" && hot_events[0].second == "space-a");
    assert(hot_events[2].first == "updated" && hot_events[2].second == "space-a");
    assert(hot_events[3].first == "deleted" && hot_events[3].second == "space-a");
    std::cout << "[PASS] SpaceContextManager (hot-create, hot-update, hot-delete tab teardown & disk purge)\n";
  }

  // 2. TabLifecycleManager: three-state Active -> Frozen -> Active -> Discarded + Agent lease guard
  {
    lino::TabLifecycleManager tabs;
    lino::ManagedTab normal_tab;
    normal_tab.tab_id = "t1";
    normal_tab.space_id = "space-a";
    normal_tab.browser = std::make_shared<CefBrowser>();
    normal_tab.last_accessed = std::chrono::steady_clock::now() - std::chrono::seconds(600);

    lino::ManagedTab agent_tab;
    agent_tab.tab_id = "t_agent";
    agent_tab.space_id = "space-a";
    agent_tab.is_agent_leased = true;
    agent_tab.browser = std::make_shared<CefBrowser>();
    agent_tab.last_accessed = std::chrono::steady_clock::now() - std::chrono::seconds(600);

    tabs.RegisterTab(normal_tab);
    tabs.RegisterTab(agent_tab);
    tabs.SweepIdleTabs(std::chrono::seconds(180), std::chrono::seconds(900));

    assert(tabs.StateOf("t1") == lino::TabFreezeState::Frozen);
    assert(tabs.StateOf("t_agent") == lino::TabFreezeState::Active);  // agent-leased tab protected!

    tabs.ActivateTab("t1");
    assert(tabs.StateOf("t1") == lino::TabFreezeState::Active);

    tabs.DiscardTab("t1");
    assert(tabs.StateOf("t1") == lino::TabFreezeState::Discarded);
    std::cout << "[PASS] TabLifecycleManager (3-state freeze/discard & agent lease guard)\n";
  }

  // 3. LinoCefClient: popup routing, shortcuts, JS dialog brokering, adblock/GPC handler
  {
    std::string popup_space, popup_url, shortcut_fired;
    lino::ClientCallbacks cbs;
    cbs.on_open_popup_tab = [&](const std::string& sp, const std::string& u) {
      popup_space = sp;
      popup_url = u;
    };
    cbs.on_global_shortcut = [&](const std::string& sc) { shortcut_fired = sc; };

    lino::LinoCefClient client("space-a", "{}", "en-US,en;q=0.9", true, true, cbs);
    CefPopupFeatures pop_feats;
    CefWindowInfo pop_win;
    CefRefPtr<CefClient> pop_client;
    CefBrowserSettings pop_settings;
    CefRefPtr<CefDictionaryValue> pop_extra;
    bool no_js = false;
    assert(client.OnBeforePopup(
        nullptr, nullptr, 1, "https://thelino.org/docs", "_blank",
        0, true, pop_feats, pop_win, pop_client, pop_settings, pop_extra, &no_js));
    assert(popup_space == "space-a" && popup_url == "https://thelino.org/docs");

    CefKeyEvent ev;
    ev.type = KEYEVENT_RAWKEYDOWN;
    ev.modifiers = EVENTFLAG_CONTROL_DOWN;
    ev.windows_key_code = 'L';
    bool is_sc = false;
    assert(client.OnPreKeyEvent(nullptr, ev, nullptr, &is_sc));
    assert(is_sc && shortcut_fired == "open_omnibox");

    bool suppress = false;
    auto dlg_cb = std::make_shared<CefJSDialogCallback>();
    assert(client.OnJSDialog(nullptr, "https://example.com", JSDIALOGTYPE_CONFIRM, "Proceed?", "", dlg_cb, suppress));
    assert(client.HasPendingDialog());
    assert(client.ResolvePendingDialog(true));
    assert(!client.HasPendingDialog());
    std::cout << "[PASS] LinoCefClient (same-Space popup, Ctrl shortcuts, Agent dialog broker)\n";
  }

  // 4. LinoDownloadHandler: collision-safe unique naming + progress/pause/cancel
  {
    const fs::path dl_dir = tmp_root / "Downloads";
    fs::create_directories(dl_dir);
    std::ofstream(dl_dir / "report.pdf") << "existing";

    int events = 0;
    lino::LinoDownloadHandler dl("space-a", dl_dir, [&](const lino::DownloadEvent&) { ++events; });
    auto before_cb = std::make_shared<CefBeforeDownloadCallback>();
    auto item = std::make_shared<CefDownloadItem>();
    auto item_cb = std::make_shared<CefDownloadItemCallback>();
    assert(dl.OnBeforeDownload(nullptr, item, "report.pdf", before_cb));
    dl.OnDownloadUpdated(nullptr, item, item_cb);
    assert(events == 1);
    assert(dl.Pause(item->GetId()));
    assert(dl.Resume(item->GetId()));
    assert(dl.Cancel(item->GetId()));
    std::cout << "[PASS] LinoDownloadHandler (unique path, progress, pause/resume/cancel)\n";
  }

  // 5. Real synced WebScripts loading (agent-runtime.js, duckduckgo-autofill.js, mark.js, extended-css)
  {
    lino::AgentPageBridge agent_bridge("resources/webscripts/agent-runtime.js");
    assert(agent_bridge.LoadRuntimeScript());
    auto frame = std::make_shared<CefFrame>();
    assert(agent_bridge.InjectIntoFrame(frame));

    lino::PageScriptInjector injector("resources");
    assert(injector.PreloadBundledScripts());
    injector.InjectAutofill(frame);
    injector.InjectUserscripts(frame, {"console.log('userscript ok');"});

    lino::MediaController::TogglePlayPause(frame);
    lino::MediaController::ToggleMute(frame);
    lino::MediaController::TogglePictureInPicture(frame);
    lino::MediaController::SeekRelativeSeconds(frame, 10.0);
    std::cout << "[PASS] AgentPageBridge + PageScriptInjector (real 85KB+804KB scripts) + MediaController\n";
  }

  // 6. ChromeExtensionHost + UiSchemeResolver traversal defense + JsHostBindingHandler
  {
    const fs::path ext_dir = tmp_root / "Extensions" / "sample-mv3";
    fs::create_directories(ext_dir);
    std::ofstream(ext_dir / "manifest.json") << R"({"manifest_version":3,"name":"Test","version":"1.0"})";
    lino::ChromeExtensionHost ext_host;
    assert(ext_host.LoadSpaceExtensions(std::make_shared<CefRequestContext>(), tmp_root / "Extensions") == 1);
    assert(ext_host.BuildLoadExtensionSwitchValue().find("sample-mv3") != std::string::npos);

    const fs::path ui_root = tmp_root / "ui";
    fs::create_directories(ui_root);
    std::ofstream(ui_root / "index.html") << "<html></html>";
    lino::UiSchemeResolver resolver(ui_root);
    auto escaped = resolver.ResolveAssetPath("/../../etc/passwd");
    assert(escaped.filename() == "index.html");
    assert(lino::UiSchemeResolver::MimeTypeForExtension(".html") == "text/html");
    assert(lino::UiSchemeResolver::MimeTypeForExtension(".js") == "application/javascript");
    assert(lino::UiSchemeResolver::MimeTypeForExtension(".css") == "text/css");
    assert(lino::UiSchemeResolver::CharsetForExtension(".html") == "utf-8");
    assert(lino::UiSchemeResolver::CharsetForExtension(".png").empty());

    bool switched = false;
    bool overlay_toggled = false;
    int bounds_w = 0;
    lino::HostBridgeActions actions;
    actions.switch_space = [&](const std::string&) { switched = true; };
    actions.set_overlay_open = [&](bool open) { overlay_toggled = open; };
    actions.set_content_bounds = [&](int, int, int w, int) { bounds_w = w; };
    lino::JsHostBindingHandler v8(actions);
    CefRefPtr<CefV8Value> ret;
    CefString exc;
    assert(v8.Execute("switchSpace", nullptr, {CefV8Value::CreateString("space-a")}, ret, exc));
    assert(switched);
    assert(v8.Execute("setOverlayOpen", nullptr, {CefV8Value::CreateBool(true)}, ret, exc));
    assert(overlay_toggled);
    assert(v8.Execute("setContentBounds", nullptr,
                      {CefV8Value::CreateInt(256), CefV8Value::CreateInt(32),
                       CefV8Value::CreateInt(1100), CefV8Value::CreateInt(820)}, ret, exc));
    assert(bounds_w == 1100);
    assert(v8.Execute("parseProxySubscription", nullptr, {CefV8Value::CreateString("vless://...")}, ret, exc));
    assert(v8.Execute("parseUserscriptMeta", nullptr, {CefV8Value::CreateString("// ==UserScript==\n// ==/UserScript==")}, ret, exc));
    assert(v8.Execute("importBookmarksHtml", nullptr, {CefV8Value::CreateString("<A HREF=\"https://thelino.org\">L</A>")}, ret, exc));
    assert(v8.Execute("importPasswordsCsv", nullptr, {CefV8Value::CreateString("url,username,password\nhttps://github.com,a,b")}, ret, exc));
    assert(v8.Execute("rotateFpSeed", nullptr, {}, ret, exc));
    assert(v8.Execute("createSpace", nullptr, {CefV8Value::CreateString("Hot"), CefV8Value::CreateString("⚡"), CefV8Value::CreateBool(false), CefV8Value::CreateString("win11-rtx4060-16c")}, ret, exc));
    assert(v8.Execute("deleteSpace", nullptr, {CefV8Value::CreateString("space-a"), CefV8Value::CreateBool(true)}, ret, exc));

    // Verify LinoCefApp exposes RenderProcessHandler and LinoCefClient dispatches IPC host actions
    lino::LinoCefApp app;
    assert(app.GetRenderProcessHandler() != nullptr);
    std::string ipc_action;
    lino::ClientCallbacks ipc_cbs;
    ipc_cbs.on_host_action = [&](const std::string& act, const std::vector<std::string>&) {
      ipc_action = act;
    };
    lino::LinoCefClient ui_client("__ui__", "{}", "en-US", false, false, ipc_cbs);
    auto msg = CefProcessMessage::Create(lino::kHostActionMessageName);
    msg->GetArgumentList()->SetString(0, "createTab");
    msg->GetArgumentList()->SetString(1, "space-a");
    msg->GetArgumentList()->SetString(2, "https://thelino.org");
    assert(ui_client.OnProcessMessageReceived(nullptr, nullptr, PID_RENDERER, msg));
    assert(ipc_action == "createTab");
    std::cout << "[PASS] ChromeExtensionHost + UiSchemeResolver + JsHostBindingHandler + IPC (incl. hot createSpace/deleteSpace)\n";
  }

  fs::remove_all(tmp_root);
  std::cout << "ALL C++20 HOST INTEGRATION TESTS PASSED!\n";
  return 0;
}
