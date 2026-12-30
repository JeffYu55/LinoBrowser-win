#include <atomic>
#include <filesystem>
#include <string>

#include "agent/agent_page_bridge.h"
#include "app/lino_cef_app.h"
#include "bridge/lino_core_ffi.h"
#include "bridge/ui_scheme_handler.h"
#include "client/lino_cef_client.h"
#include "space/space_context_manager.h"
#include "window/win_frame_window.h"

#if defined(_WIN32) && !defined(LINO_CEF_STUB)
#include <windows.h>

namespace {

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
    auto stream = CefStreamReader::CreateForFile(asset.string());
    if (!stream) return nullptr;
    const auto mime = lino::UiSchemeResolver::MimeTypeForExtension(asset.extension().string());
    return new CefStreamResourceHandler(mime, stream);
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

}  // namespace

int WINAPI wWinMain(HINSTANCE hInstance, HINSTANCE, LPWSTR, int) {
  CefMainArgs main_args(hInstance);

  wchar_t module_path[MAX_PATH] = {0};
  GetModuleFileNameW(nullptr, module_path, MAX_PATH);
  const auto exe_dir = std::filesystem::path(module_path).parent_path();
  const auto resources_dir = exe_dir / "resources";
  const auto ui_dir = resources_dir / "ui";
  const auto data_dir = ResolveDataDir(exe_dir);

  std::atomic<int> open_browsers{0};

  auto on_context_initialized = [&]() {
    CefRegisterSchemeHandlerFactory(
        "lino", "ui", new LinoUiSchemeHandlerFactory(ui_dir));

    lino::ClientCallbacks cbs;
    cbs.on_browser_closed = [&](int /*browser_id*/) {
      if (open_browsers.fetch_sub(1) <= 1) {
        CefQuitMessageLoop();
      }
    };

    CefRefPtr<lino::LinoCefClient> client(new lino::LinoCefClient(
        "default", "{}", "en-US,en;q=0.9", true, true, std::move(cbs)));

    CefWindowInfo window_info;
    window_info.SetAsPopup(nullptr, "Lino Browser");
    window_info.runtime_style = CEF_RUNTIME_STYLE_CHROME;

    CefBrowserSettings browser_settings;
    open_browsers.fetch_add(1);
    CefBrowserHost::CreateBrowser(
        window_info,
        client,
        "lino://ui/index.html",
        browser_settings,
        nullptr,
        nullptr);
  };

  CefRefPtr<lino::LinoCefApp> app(new lino::LinoCefApp(on_context_initialized));

  // Handle Chromium renderer, GPU, and utility subprocesses before initializing browser services.
  const int sub_exit = CefExecuteProcess(main_args, app.get(), nullptr);
  if (sub_exit >= 0) {
    return sub_exit;
  }

  std::error_code ec;
  std::filesystem::create_directories(data_dir, ec);
  if (!lino_core_init(resources_dir.string().c_str(), data_dir.string().c_str())) {
    return 1;
  }

  CefSettings settings;
  settings.no_sandbox = 1;
  const auto root_cache = data_dir / "CefRoot";
  std::filesystem::create_directories(root_cache, ec);
  lino::SetCefStringField(settings.root_cache_path, root_cache.string());
  lino::SetCefStringField(settings.locale, "en-US");

  if (!CefInitialize(main_args, settings, app.get(), nullptr)) {
    lino_core_shutdown();
    return 2;
  }

  CefRunMessageLoop();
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
  window_info.runtime_style = CEF_RUNTIME_STYLE_CHROME;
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
