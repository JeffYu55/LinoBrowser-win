#include "app/lino_cef_app.h"

namespace lino {

void LinoBrowserProcessHandler::OnContextInitialized() {
  // SpaceContextManager & WinFrameWindow bootstrap happens on UI thread once CEF context is ready.
}

LinoCefApp::LinoCefApp()
    : browser_process_handler_(std::make_shared<LinoBrowserProcessHandler>()) {}

void LinoCefApp::OnBeforeCommandLineProcessing(
    const CefString& /*process_type*/,
    CefRefPtr<CefCommandLine> command_line) {
  if (!command_line) return;

  // CEF 159 uses Chrome Bootstrap by default (legacy --enable-chrome-runtime was removed);
  // per-window Chrome Style (`CEF_RUNTIME_STYLE_CHROME`) activates full MV3 ExtensionSystem per Space.
  command_line->AppendSwitch("site-per-process");

  // Strip Blink AutomationControlled / navigator.webdriver automation markers at kernel startup.
  command_line->AppendSwitchWithValue("disable-blink-features", "AutomationControlled");

  // Hardened privacy defaults matching Lino's zero-leak guarantee.
  command_line->AppendSwitchWithValue(
      "force-webrtc-ip-handling-policy", "disable_non_proxied_udp");
  command_line->AppendSwitch("disable-background-networking");
  command_line->AppendSwitch("disable-domain-reliability");
  command_line->AppendSwitch("no-pings");
  command_line->AppendSwitchWithValue("disable-features", "SpeculationRulesPrefetch");
}

CefRefPtr<CefBrowserProcessHandler> LinoCefApp::GetBrowserProcessHandler() {
  return browser_process_handler_;
}

}  // namespace lino
