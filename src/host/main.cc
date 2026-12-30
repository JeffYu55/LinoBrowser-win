#include <filesystem>
#include <string>

#include "agent/agent_page_bridge.h"
#include "app/lino_cef_app.h"
#include "bridge/lino_core_ffi.h"
#include "space/space_context_manager.h"
#include "window/win_frame_window.h"

namespace {

int RunLinoHost(const std::filesystem::path& exe_dir) {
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

  // In full Windows CEF 159 build, CefExecuteProcess / CefInitialize / CefRunMessageLoop run here
  // with LinoCefApp and CefWindowInfo.runtime_style = CEF_RUNTIME_STYLE_CHROME.
  CefWindowInfo window_info;
  window_info.runtime_style = CEF_RUNTIME_STYLE_CHROME;
  (void)window_info;
  auto app = std::make_shared<lino::LinoCefApp>();
  (void)app;

  lino_core_shutdown();
  return 0;
}

}  // namespace

#if defined(_WIN32) && !defined(LINO_CEF_STUB)
#include <windows.h>

int WINAPI wWinMain(HINSTANCE, HINSTANCE, LPWSTR, int) {
  wchar_t module_path[MAX_PATH] = {0};
  GetModuleFileNameW(nullptr, module_path, MAX_PATH);
  return RunLinoHost(std::filesystem::path(module_path).parent_path());
}
#else
int main(int /*argc*/, char* argv[]) {
  return RunLinoHost(std::filesystem::path(argv[0]).parent_path());
}
#endif
