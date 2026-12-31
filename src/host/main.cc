#include <algorithm>
#include <atomic>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <filesystem>
#include <functional>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <vector>

#include "agent/agent_page_bridge.h"
#include "app/lino_cef_app.h"
#include "bridge/lino_core_ffi.h"
#include "bridge/ui_scheme_handler.h"
#include "client/lino_cef_client.h"
#include "space/space_context_manager.h"
#include "tabs/tab_lifecycle_manager.h"
#include "window/win_frame_window.h"

#if defined(_WIN32) && !defined(LINO_CEF_STUB)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>

extern "C" void LinoOnRustSpaceEvent(const char* event_json, void* user_data);

namespace {

std::string PathToUtf8(const std::filesystem::path& p) {
  const auto u8 = p.u8string();
  return std::string(reinterpret_cast<const char*>(u8.data()), u8.size());
}

constexpr const char* kDefaultSpaceId = "00000000-0000-4000-8000-000000000001";
constexpr const char* kInitialTabId = "tab-welcome";
constexpr const char* kInitialTabUrl = "https://thelino.org";

class LinoClosureTask : public CefTask {
 public:
  explicit LinoClosureTask(std::function<void()> fn) : fn_(std::move(fn)) {}
  void Execute() override {
    if (fn_) fn_();
  }

 private:
  std::function<void()> fn_;
  IMPLEMENT_REFCOUNTING(LinoClosureTask);
};

std::string JsonEscape(const std::string& input) {
  std::string out;
  out.reserve(input.size() + 8);
  for (unsigned char c : input) {
    switch (c) {
      case '\"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\b': out += "\\b"; break;
      case '\f': out += "\\f"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (c < 0x20) {
          char buf[8];
          std::snprintf(buf, sizeof(buf), "\\u%04x", static_cast<unsigned int>(c));
          out += buf;
        } else {
          out.push_back(static_cast<char>(c));
        }
        break;
    }
  }
  return out;
}

std::string NormalizeNavigationUrl(const std::string& raw) {
  std::string trimmed = raw;
  const auto first = trimmed.find_first_not_of(" \t\r\n");
  if (first == std::string::npos) return "about:blank";
  const auto last = trimmed.find_last_not_of(" \t\r\n");
  trimmed = trimmed.substr(first, last - first + 1);
  if (trimmed.empty()) return "about:blank";

  const auto scheme_pos = trimmed.find("://");
  if (scheme_pos != std::string::npos ||
      trimmed.rfind("about:", 0) == 0 ||
      trimmed.rfind("data:", 0) == 0 ||
      trimmed.rfind("javascript:", 0) == 0 ||
      trimmed.rfind("chrome:", 0) == 0 ||
      trimmed.rfind("devtools:", 0) == 0) {
    return trimmed;
  }
  return "https://" + trimmed;
}

class LinoUiSchemeHandlerFactory : public CefSchemeHandlerFactory {
 public:
  explicit LinoUiSchemeHandlerFactory(std::filesystem::path ui_dist_root)
      : resolver_(std::move(ui_dist_root)) {}

  CefRefPtr<CefResourceHandler> Create(
      CefRefPtr<CefBrowser> /*browser*/,
      CefRefPtr<CefFrame> /*frame*/,
      const CefString& /*scheme_name*/,
      CefRefPtr<CefRequest> request) override {
    if (!request) return nullptr;
    CefURLParts parts;
    std::string url_path = "/index.html";
    if (CefParseURL(request->GetURL(), parts)) {
      const std::string parsed = lino::ToStdString(CefString(&parts.path));
      if (!parsed.empty()) url_path = parsed;
    }
    const auto asset = resolver_.ResolveAssetPath(url_path);
    auto stream = CefStreamReader::CreateForFile(CefString(asset.wstring()));
    if (!stream) return nullptr;

    const std::string ext = asset.extension().string();
    const std::string mime = lino::UiSchemeResolver::MimeTypeForExtension(ext);
    const std::string charset = lino::UiSchemeResolver::CharsetForExtension(ext);

    CefResponse::HeaderMap headers;
    headers.emplace("Cache-Control", "no-cache");
    if (!charset.empty()) {
      headers.emplace("Content-Type", mime + "; charset=" + charset);
    }
    // Pass bare MIME type to CefStreamResourceHandler so CefResponse::SetMimeType receives
    // e.g. "text/html" (not "text/html; charset=utf-8") and Blink parses HTML/JS/CSS properly.
    return new CefStreamResourceHandler(200, "OK", mime, headers, stream);
  }

 private:
  lino::UiSchemeResolver resolver_;
  IMPLEMENT_REFCOUNTING(LinoUiSchemeHandlerFactory);
};

std::filesystem::path ResolveDataDir(const std::filesystem::path& exe_dir) {
  wchar_t local_app_data[MAX_PATH] = {0};
  if (GetEnvironmentVariableW(L"LOCALAPPDATA", local_app_data, MAX_PATH) > 0) {
    return std::filesystem::path(local_app_data) / "Lino";
  }
  return exe_dir / "data";
}

class LinoHostController {
 public:
  void OnRustSpaceEvent(const char* event_json) {
    if (!event_json) return;
    std::string payload(event_json);
    CefPostTask(TID_UI, new LinoClosureTask([this, payload = std::move(payload)]() {
      if (!is_shutting_down_) {
        PushJsEventRaw("lino:space-event", payload);
      }
    }));
  }

  LinoHostController(
      std::filesystem::path ui_dir,
      std::filesystem::path spaces_dir)
      : ui_dir_(std::move(ui_dir)),
        main_window_("Lino Browser"),
        space_manager_(std::move(spaces_dir)) {}

  void Initialize() {
    CefRegisterSchemeHandlerFactory(
        "lino", "ui", new LinoUiSchemeHandlerFactory(ui_dir_));

    main_window_.SetOnResize([this](int width, int height) {
      LayoutAllBrowsers(width, height);
    });
    main_window_.SetOnClose([this]() {
      return BeginShutdown();
    });
    main_window_.SetOnFocus([this]() {
      FocusActiveBrowser();
    });

    if (!main_window_.Create()) {
      CefQuitMessageLoop();
      return;
    }
    main_window_.Show();

    // Subscribe to Rust SpaceEventBus so CLI/MCP hot-create/update/delete events push live to UI.
    lino_core_register_space_event_callback(&LinoOnRustSpaceEvent, this);

    // Pre-initialize default Space context.
    space_manager_.GetOrCreateSpaceContext(active_space_id_, false, "{}", true, true);

    // Create the embedded React UI shell child browser (Alloy style: zero native Chrome toolbar).
    lino::ClientCallbacks ui_cbs;
    ui_cbs.on_after_created = [this](CefRefPtr<CefBrowser> browser) {
      ui_browser_ = std::move(browser);
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);

      // Launch the initial welcome tab inside the content viewport slot.
      if (!tab_manager_.FindTab(kInitialTabId)) {
        CreateAndActivateTab(active_space_id_, kInitialTabUrl, kInitialTabId);
      }
    };
    ui_cbs.on_browser_closed = [this](int /*browser_id*/) {
      ui_browser_ = nullptr;
      OnAnyBrowserClosed();
    };
    ui_cbs.on_host_action = [this](const std::string& action, const std::vector<std::string>& args) {
      HandleHostAction(action, args);
    };
    ui_cbs.on_global_shortcut = [this](const std::string& shortcut) {
      PushShortcutEvent(shortcut);
    };

    CefRefPtr<lino::LinoCefClient> ui_client(new lino::LinoCefClient(
        "__ui__", "{}", "en-US,en;q=0.9", false, false, std::move(ui_cbs)));

    const auto cs = main_window_.GetClientSize();
    CefWindowInfo window_info;
    window_info.SetAsChild(
        static_cast<HWND>(main_window_.NativeHandle()),
        CefRect(0, 0, cs.width, cs.height));
    window_info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;

    CefBrowserSettings browser_settings;
    open_browsers_.fetch_add(1);
    CefBrowserHost::CreateBrowser(
        window_info,
        ui_client,
        "lino://ui/index.html",
        browser_settings,
        nullptr,
        nullptr);
  }

 private:
  CefRect ComputeContentSlotRect(int client_w, int client_h) const {
    if (has_custom_slot_bounds_ && slot_w_ > 0 && slot_h_ > 0) {
      const int x = std::clamp(slot_x_, 0, std::max(0, client_w));
      const int y = std::clamp(slot_y_, 0, std::max(0, client_h));
      const int w = std::clamp(slot_w_, 0, std::max(0, client_w - x));
      const int h = std::clamp(slot_h_, 0, std::max(0, client_h - y));
      if (w > 0 && h > 0) {
        return CefRect(x, y, w, h);
      }
    }
    const double scale = main_window_.GetDpiScale();
    const int sidebar_w = static_cast<int>(std::lround(256.0 * scale));
    const int topbar_h = static_cast<int>(std::lround(32.0 * scale));
    const int w = std::max(0, client_w - sidebar_w);
    const int h = std::max(0, client_h - topbar_h);
    return CefRect(sidebar_w, topbar_h, w, h);
  }

  void LayoutAllBrowsers(int client_w, int client_h) {
    if (client_w <= 0 || client_h <= 0) return;

    if (ui_browser_ && ui_browser_->GetHost()) {
      if (HWND ui_hwnd = ui_browser_->GetHost()->GetWindowHandle()) {
        SetWindowPos(
            ui_hwnd,
            HWND_BOTTOM,
            0,
            0,
            client_w,
            client_h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW);
      }
    }

    const CefRect slot = ComputeContentSlotRect(client_w, client_h);
    auto browsers = tab_manager_.AllLiveBrowsers();
    auto* active_tab = tab_manager_.FindTab(active_tab_id_);
    CefBrowser* active_browser =
        (!overlay_open_ && active_tab && active_tab->browser)
            ? active_tab->browser.get()
            : nullptr;

    for (const auto& browser : browsers) {
      if (!browser || !browser->GetHost()) continue;
      HWND tab_hwnd = browser->GetHost()->GetWindowHandle();
      if (!tab_hwnd) continue;

      if (browser.get() == active_browser && slot.width > 0 && slot.height > 0) {
        browser->GetHost()->WasHidden(false);
        SetWindowPos(
            tab_hwnd,
            HWND_TOP,
            slot.x,
            slot.y,
            slot.width,
            slot.height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW);
      } else {
        ShowWindow(tab_hwnd, SW_HIDE);
        browser->GetHost()->WasHidden(true);
      }
    }
  }

  void FocusActiveBrowser() {
    if (!overlay_open_) {
      if (auto* tab = tab_manager_.FindTab(active_tab_id_)) {
        if (tab->browser && tab->browser->GetHost()) {
          tab->browser->GetHost()->SetFocus(true);
          return;
        }
      }
    }
    if (ui_browser_ && ui_browser_->GetHost()) {
      ui_browser_->GetHost()->SetFocus(true);
    }
  }

  void CreateAndActivateTab(
      const std::string& space_id,
      const std::string& raw_url,
      const std::string& requested_tab_id = "") {
    if (is_shutting_down_ || !main_window_.NativeHandle()) return;

    const std::string sid = space_id.empty() ? active_space_id_ : space_id;
    const std::string tab_id = requested_tab_id.empty()
                                   ? ("tab-host-" + std::to_string(tab_seq_++))
                                   : requested_tab_id;
    const std::string url = NormalizeNavigationUrl(raw_url);

    // If a tab with this ID already exists, activate & navigate it instead of duplicating.
    if (auto* existing = tab_manager_.FindTab(tab_id)) {
      active_space_id_ = existing->space_id;
      active_tab_id_ = tab_id;
      if (existing->browser && existing->browser->GetMainFrame() && !url.empty()) {
        existing->browser->GetMainFrame()->LoadURL(url);
      }
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
      return;
    }

    lino::ManagedTab managed;
    managed.tab_id = tab_id;
    managed.space_id = sid;
    managed.url = url;
    managed.title = url;
    managed.state = lino::TabFreezeState::Active;
    tab_manager_.RegisterTab(std::move(managed));

    active_space_id_ = sid;
    active_tab_id_ = tab_id;

    auto req_ctx = space_manager_.GetOrCreateSpaceContext(sid, false, "{}", true, true);

    lino::ClientCallbacks tab_cbs;
    tab_cbs.on_after_created = [this, tab_id](CefRefPtr<CefBrowser> browser) {
      if (is_shutting_down_) {
        if (browser && browser->GetHost()) browser->GetHost()->CloseBrowser(true);
        return;
      }
      tab_manager_.AttachBrowser(tab_id, std::move(browser));
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
    };
    tab_cbs.on_browser_closed = [this](int browser_id) {
      tab_manager_.DetachBrowser(browser_id);
      OnAnyBrowserClosed();
    };
    tab_cbs.on_title_changed = [this](int browser_id, const std::string& title) {
      if (auto* tab = tab_manager_.FindTabByBrowserId(browser_id)) {
        tab->title = title;
        PushJsEventRaw(
            "lino:tab-event",
            "{\"type\":\"titleChanged\",\"tabId\":\"" + JsonEscape(tab->tab_id) +
                "\",\"title\":\"" + JsonEscape(title) + "\"}");
      }
    };
    tab_cbs.on_url_changed = [this](int browser_id, const std::string& new_url) {
      if (auto* tab = tab_manager_.FindTabByBrowserId(browser_id)) {
        tab->url = new_url;
        PushJsEventRaw(
            "lino:tab-event",
            "{\"type\":\"urlChanged\",\"tabId\":\"" + JsonEscape(tab->tab_id) +
                "\",\"url\":\"" + JsonEscape(new_url) + "\"}");
      }
    };
    tab_cbs.on_open_popup_tab = [this](const std::string& popup_space_id, const std::string& popup_url) {
      const std::string new_id = "tab-popup-" + std::to_string(tab_seq_++);
      CreateAndActivateTab(popup_space_id, popup_url, new_id);
      PushJsEventRaw(
          "lino:tab-event",
          "{\"type\":\"popupOpened\",\"tabId\":\"" + JsonEscape(new_id) +
              "\",\"spaceId\":\"" + JsonEscape(popup_space_id) +
              "\",\"url\":\"" + JsonEscape(popup_url) + "\"}");
    };
    tab_cbs.on_global_shortcut = [this](const std::string& shortcut) {
      PushShortcutEvent(shortcut);
    };

    CefRefPtr<lino::LinoCefClient> tab_client(new lino::LinoCefClient(
        sid, "{}", "en-US,en;q=0.9", true, true, std::move(tab_cbs)));

    const auto cs = main_window_.GetClientSize();
    const CefRect slot = ComputeContentSlotRect(cs.width, cs.height);
    CefWindowInfo window_info;
    window_info.SetAsChild(static_cast<HWND>(main_window_.NativeHandle()), slot);
    window_info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;

    CefBrowserSettings browser_settings;
    open_browsers_.fetch_add(1);
    CefBrowserHost::CreateBrowser(
        window_info,
        tab_client,
        url,
        browser_settings,
        nullptr,
        req_ctx);
  }

  void ActivateTab(const std::string& tab_id) {
    auto* tab = tab_manager_.FindTab(tab_id);
    if (!tab) return;
    tab_manager_.ActivateTab(tab_id);
    active_space_id_ = tab->space_id;
    active_tab_id_ = tab_id;
    const auto cs = main_window_.GetClientSize();
    LayoutAllBrowsers(cs.width, cs.height);
  }

  void HandleHostAction(const std::string& action, const std::vector<std::string>& args) {
    auto get_arg = [&](size_t idx) -> std::string {
      return idx < args.size() ? args[idx] : "";
    };

    if (action == "navigate") {
      const std::string tab_id = get_arg(0).empty() ? active_tab_id_ : get_arg(0);
      const std::string url = NormalizeNavigationUrl(get_arg(1));
      if (auto* tab = tab_manager_.FindTab(tab_id)) {
        tab->url = url;
        if (tab->browser && tab->browser->GetMainFrame()) {
          tab->browser->GetMainFrame()->LoadURL(url);
        } else {
          CreateAndActivateTab(tab->space_id, url, tab_id);
        }
      } else {
        CreateAndActivateTab(active_space_id_, url, tab_id);
      }
      return;
    }

    if (action == "createTab") {
      CreateAndActivateTab(get_arg(0), get_arg(1), get_arg(2));
      return;
    }

    if (action == "closeTab") {
      const std::string tab_id = get_arg(0);
      std::string space_id = active_space_id_;
      if (auto* tab = tab_manager_.FindTab(tab_id)) {
        space_id = tab->space_id;
      }
      tab_manager_.CloseTab(tab_id);
      if (active_tab_id_ == tab_id) {
        active_tab_id_ = tab_manager_.FirstTabInSpace(space_id);
      }
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
      return;
    }

    if (action == "activateTab") {
      ActivateTab(get_arg(0));
      return;
    }

    if (action == "freezeTab") {
      tab_manager_.FreezeTab(get_arg(0));
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
      return;
    }

    if (action == "switchSpace") {
      const std::string sid = get_arg(0);
      if (!sid.empty()) {
        active_space_id_ = sid;
        space_manager_.GetOrCreateSpaceContext(sid, false, "{}", true, true);
        active_tab_id_ = tab_manager_.FirstTabInSpace(sid);
        const auto cs = main_window_.GetClientSize();
        LayoutAllBrowsers(cs.width, cs.height);
      }
      return;
    }

    if (action == "updateSpaceEnv") {
      const std::string sid = get_arg(0);
      const std::string env_json = get_arg(1);
      if (!sid.empty()) {
        space_manager_.GetOrCreateSpaceContext(sid, false, env_json, true, true);
        space_manager_.ApplySpaceEnvironment(sid, env_json, true, true);
      }
      return;
    }

    if (action == "createSpace") {
      const std::string name = get_arg(0);
      const std::string emoji = get_arg(1);
      const bool ephemeral = (get_arg(2) == "true" || get_arg(2) == "1");
      const std::string preset_id = get_arg(3);
      char* ev_json = lino_core_create_space_json(
          name.c_str(), emoji.c_str(), ephemeral, preset_id.c_str());
      if (ev_json) {
        lino_core_string_free(ev_json);
      }
      return;
    }

    if (action == "deleteSpace") {
      const std::string sid = get_arg(0);
      const bool purge = (get_arg(1) != "false" && get_arg(1) != "0");
      if (!sid.empty()) {
        lino_core_delete_space(sid.c_str(), purge);
        space_manager_.HotDeleteSpace(sid, &tab_manager_, purge);
        if (active_space_id_ == sid) {
          active_space_id_ = kDefaultSpaceId;
          active_tab_id_ = tab_manager_.FirstTabInSpace(active_space_id_);
        }
        const auto cs = main_window_.GetClientSize();
        LayoutAllBrowsers(cs.width, cs.height);
      }
      return;
    }

    if (action == "windowAction") {
      const std::string cmd = get_arg(0);
      if (cmd == "minimize") main_window_.Minimize();
      else if (cmd == "maximize") main_window_.ToggleMaximize();
      else if (cmd == "close") main_window_.Close();
      else if (cmd == "drag") main_window_.StartWindowDrag();
      return;
    }

    if (action == "setContentBounds") {
      slot_x_ = std::atoi(get_arg(0).c_str());
      slot_y_ = std::atoi(get_arg(1).c_str());
      slot_w_ = std::atoi(get_arg(2).c_str());
      slot_h_ = std::atoi(get_arg(3).c_str());
      has_custom_slot_bounds_ = (slot_w_ > 0 && slot_h_ > 0);
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
      return;
    }

    if (action == "setOverlayOpen") {
      overlay_open_ = (get_arg(0) == "true" || get_arg(0) == "1");
      const auto cs = main_window_.GetClientSize();
      LayoutAllBrowsers(cs.width, cs.height);
      if (overlay_open_ && ui_browser_ && ui_browser_->GetHost()) {
        ui_browser_->GetHost()->SetFocus(true);
      }
      return;
    }

    if (action == "navAction") {
      auto* tab = tab_manager_.FindTab(active_tab_id_);
      if (!tab || !tab->browser) return;
      const std::string cmd = get_arg(0);
      if (cmd == "goBack" && tab->browser->CanGoBack()) tab->browser->GoBack();
      else if (cmd == "goForward" && tab->browser->CanGoForward()) tab->browser->GoForward();
      else if (cmd == "reload") tab->browser->Reload();
      return;
    }
  }

  void PushShortcutEvent(const std::string& shortcut) {
    PushJsEventRaw(
        "lino:shortcut",
        "{\"action\":\"" + JsonEscape(shortcut) + "\"}");
  }

  void PushJsEventRaw(const std::string& event_name, const std::string& json_payload) {
    if (!ui_browser_ || !ui_browser_->GetMainFrame()) return;
    const std::string script =
        "window.dispatchEvent(new CustomEvent(\"" + JsonEscape(event_name) +
        "\", { detail: " + (json_payload.empty() ? "null" : json_payload) + " }));";
    ui_browser_->GetMainFrame()->ExecuteJavaScript(script, "lino://internal/host-event", 0);
  }

  bool BeginShutdown() {
    if (is_shutting_down_) return true;
    is_shutting_down_ = true;

    if (open_browsers_.load() <= 0) {
      CefQuitMessageLoop();
      return false;
    }

    auto browsers = tab_manager_.AllLiveBrowsers();
    for (const auto& browser : browsers) {
      if (browser && browser->GetHost()) {
        browser->GetHost()->CloseBrowser(true);
      }
    }
    if (ui_browser_ && ui_browser_->GetHost()) {
      ui_browser_->GetHost()->CloseBrowser(true);
    }
    return true;
  }

  void OnAnyBrowserClosed() {
    if (open_browsers_.fetch_sub(1) <= 1) {
      main_window_.DestroyNow();
      CefQuitMessageLoop();
    }
  }

  std::filesystem::path ui_dir_;
  lino::WinFrameWindow main_window_;
  lino::SpaceContextManager space_manager_;
  lino::TabLifecycleManager tab_manager_;
  CefRefPtr<CefBrowser> ui_browser_;

  std::string active_space_id_ = kDefaultSpaceId;
  std::string active_tab_id_;
  bool overlay_open_ = false;
  bool has_custom_slot_bounds_ = false;
  int slot_x_ = 0;
  int slot_y_ = 0;
  int slot_w_ = 0;
  int slot_h_ = 0;
  bool is_shutting_down_ = false;
  std::atomic<int> open_browsers_{0};
  uint64_t tab_seq_ = 1;
};

}  // namespace

extern "C" void LinoOnRustSpaceEvent(const char* event_json, void* user_data) {
  if (!user_data) return;
  static_cast<LinoHostController*>(user_data)->OnRustSpaceEvent(event_json);
}

int WINAPI wWinMain(HINSTANCE hInstance, HINSTANCE, LPWSTR, int) {
  CefMainArgs main_args(hInstance);

  wchar_t module_path[MAX_PATH] = {0};
  GetModuleFileNameW(nullptr, module_path, MAX_PATH);
  const auto exe_dir = std::filesystem::path(module_path).parent_path();
  const auto resources_dir = exe_dir / "resources";
  const auto ui_dir = resources_dir / "ui";
  const auto data_dir = ResolveDataDir(exe_dir);
  const auto root_cache = data_dir / "CefRoot";
  const auto spaces_dir = root_cache / "Spaces";

  std::unique_ptr<LinoHostController> controller;

  auto on_context_initialized = [&]() {
    controller = std::make_unique<LinoHostController>(ui_dir, spaces_dir);
    controller->Initialize();
  };

  CefRefPtr<lino::LinoCefApp> app(new lino::LinoCefApp(on_context_initialized));

  // Handle Chromium renderer, GPU, and utility subprocesses before initializing browser services.
  const int sub_exit = CefExecuteProcess(main_args, app.get(), nullptr);
  if (sub_exit >= 0) {
    return sub_exit;
  }

  std::error_code ec;
  std::filesystem::create_directories(data_dir, ec);
  std::filesystem::create_directories(root_cache, ec);
  std::filesystem::create_directories(spaces_dir, ec);
  const std::string resources_utf8 = PathToUtf8(resources_dir);
  const std::string data_utf8 = PathToUtf8(data_dir);
  const std::string root_cache_utf8 = PathToUtf8(root_cache);
  if (!lino_core_init(resources_utf8.c_str(), data_utf8.c_str())) {
    return 1;
  }

  CefSettings settings;
  settings.no_sandbox = 1;
  lino::SetCefStringField(settings.root_cache_path, root_cache_utf8);
  lino::SetCefStringField(settings.locale, "en-US");

  if (!CefInitialize(main_args, settings, app.get(), nullptr)) {
    lino_core_shutdown();
    return 2;
  }

  CefRunMessageLoop();
  controller.reset();
  CefShutdown();
  lino_core_shutdown();
  return 0;
}

#else

namespace {

int RunLinoStubHost(const std::filesystem::path& exe_dir) {
  const auto resources_dir = exe_dir / "resources";
  const auto data_dir = exe_dir / "data";

  if (!lino_core_init(resources_dir.string().c_str(), data_dir.string().c_str())) {
    return 1;
  }

  lino::AgentPageBridge agent_bridge(resources_dir / "webscripts" / "agent-runtime.js");
  agent_bridge.LoadRuntimeScript();

  lino::SpaceContextManager space_manager(data_dir / "Spaces");
  lino::WinFrameWindow main_window("Lino Browser");
  if (!main_window.Create()) {
    lino_core_shutdown();
    return 2;
  }
  main_window.Show();

  CefWindowInfo window_info;
  window_info.runtime_style = CEF_RUNTIME_STYLE_ALLOY;
  (void)window_info;
  auto app = lino::MakeCefObject<lino::LinoCefApp>();
  (void)app;

  lino_core_shutdown();
  return 0;
}

}  // namespace

int main(int /*argc*/, char* argv[]) {
  return RunLinoStubHost(std::filesystem::path(argv[0]).parent_path());
}
#endif
