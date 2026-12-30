#pragma once

#include <string>

#include "cef_compat.h"

namespace lino {

/// Intercepts network requests per Space for adblock-rust filtering, Link Tracking Parameter
/// stripping, Global Privacy Control (`Sec-GPC: 1`), and per-Space `Accept-Language`.
class LinoResourceRequestHandler : public CefResourceRequestHandler {
 public:
  LinoResourceRequestHandler(
      std::string privacy_settings_json,
      std::string accept_language,
      bool enable_gpc,
      bool strip_link_trackers,
      std::string platform_version = "15.0.0",
      std::string chrome_major = "159");

  ReturnValue OnBeforeResourceLoad(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      CefRefPtr<CefRequest> request,
      CefRefPtr<CefCallback> callback) override;

 private:
  std::string privacy_settings_json_;
  std::string accept_language_;
  bool enable_gpc_;
  bool strip_link_trackers_;
  std::string platform_version_;
  std::string chrome_major_;
  IMPLEMENT_REFCOUNTING(LinoResourceRequestHandler);
};

}  // namespace lino
