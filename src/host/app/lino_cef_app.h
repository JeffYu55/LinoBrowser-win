#pragma once

#include <functional>

#include "cef_compat.h"

namespace lino {

class LinoBrowserProcessHandler : public CefBrowserProcessHandler {
 public:
  explicit LinoBrowserProcessHandler(std::function<void()> on_context_initialized = nullptr);
  void OnContextInitialized() override;

 private:
  std::function<void()> on_context_initialized_;
  IMPLEMENT_REFCOUNTING(LinoBrowserProcessHandler);
};

class LinoRenderProcessHandler : public CefRenderProcessHandler {
 public:
  void OnContextCreated(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      CefRefPtr<CefV8Context> context) override;

 private:
  IMPLEMENT_REFCOUNTING(LinoRenderProcessHandler);
};

/// Main CEF application handler enforcing privacy command-line flags,
/// registering the internal `lino://` UI scheme, and injecting `window.linoHost`
/// exclusively into the internal `lino://ui/` shell renderer context.
class LinoCefApp : public CefApp {
 public:
  explicit LinoCefApp(std::function<void()> on_context_initialized = nullptr);

  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override;

  void OnRegisterCustomSchemes(CefRawPtr<CefSchemeRegistrar> registrar) override;

  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override;
  CefRefPtr<CefRenderProcessHandler> GetRenderProcessHandler() override;

 private:
  CefRefPtr<LinoBrowserProcessHandler> browser_process_handler_;
  CefRefPtr<LinoRenderProcessHandler> render_process_handler_;
  IMPLEMENT_REFCOUNTING(LinoCefApp);
};

}  // namespace lino
