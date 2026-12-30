#pragma once

#include "cef_compat.h"

namespace lino {

class LinoBrowserProcessHandler : public CefBrowserProcessHandler {
 public:
  void OnContextInitialized() override;
};

/// Main CEF Chrome-Runtime application handler enforcing privacy command-line flags.
class LinoCefApp : public CefApp {
 public:
  LinoCefApp();

  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override;

  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override;

 private:
  CefRefPtr<LinoBrowserProcessHandler> browser_process_handler_;
};

}  // namespace lino
