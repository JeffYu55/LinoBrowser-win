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

/// Main CEF Chrome-Runtime application handler enforcing privacy command-line flags
/// and registering the internal `lino://` UI scheme.
class LinoCefApp : public CefApp {
 public:
  explicit LinoCefApp(std::function<void()> on_context_initialized = nullptr);

  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override;

  void OnRegisterCustomSchemes(CefRawPtr<CefSchemeRegistrar> registrar) override;

  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override;

 private:
  CefRefPtr<LinoBrowserProcessHandler> browser_process_handler_;
  IMPLEMENT_REFCOUNTING(LinoCefApp);
};

}  // namespace lino
