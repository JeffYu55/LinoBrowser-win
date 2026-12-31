#include "app/lino_cef_app.h"

#include "bridge/js_host_binding.h"

namespace lino {

LinoBrowserProcessHandler::LinoBrowserProcessHandler(std::function<void()> on_context_initialized)
    : on_context_initialized_(std::move(on_context_initialized)) {}

void LinoBrowserProcessHandler::OnContextInitialized() {
  if (on_context_initialized_) {
    on_context_initialized_();
  }
}

void LinoRenderProcessHandler::OnContextCreated(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> frame,
    CefRefPtr<CefV8Context> context) {
  if (!frame || !context || !frame->IsMain()) return;
  const std::string url = ToStdString(frame->GetURL());
  // Security & anti-detect guarantee: expose window.linoHost ONLY to internal lino://ui/ shell.
  if (url.rfind("lino://ui/", 0) != 0 && url != "lino://ui") {
    return;
  }
  auto handler = MakeCefObject<JsHostBindingHandler>(frame);
  RegisterLinoHostOnWindow(context, handler);
}

LinoCefApp::LinoCefApp(std::function<void()> on_context_initialized)
    : browser_process_handler_(
          MakeCefObject<LinoBrowserProcessHandler>(std::move(on_context_initialized))),
      render_process_handler_(MakeCefObject<LinoRenderProcessHandler>()) {}

void LinoCefApp::OnBeforeCommandLineProcessing(
    const CefString& /*process_type*/,
    CefRefPtr<CefCommandLine> command_line) {
  if (!command_line) return;

  // CEF Chrome-Style (`CEF_RUNTIME_STYLE_CHROME`) activates full MV3 ExtensionSystem per Space.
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

void LinoCefApp::OnRegisterCustomSchemes(CefRawPtr<CefSchemeRegistrar> registrar) {
  if (!registrar) return;
  registrar->AddCustomScheme(
      "lino",
      CEF_SCHEME_OPTION_STANDARD | CEF_SCHEME_OPTION_SECURE |
          CEF_SCHEME_OPTION_CORS_ENABLED | CEF_SCHEME_OPTION_FETCH_ENABLED);
}

CefRefPtr<CefBrowserProcessHandler> LinoCefApp::GetBrowserProcessHandler() {
  return browser_process_handler_;
}

CefRefPtr<CefRenderProcessHandler> LinoCefApp::GetRenderProcessHandler() {
  return render_process_handler_;
}

}  // namespace lino
