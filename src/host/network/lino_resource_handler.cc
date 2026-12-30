#include "network/lino_resource_handler.h"

#include "bridge/lino_core_ffi.h"

namespace lino {

namespace {

const char* ResourceTypeName(int rt) {
  switch (rt) {
    case 0: return "main_frame";
    case 1: return "sub_frame";
    case 2: return "stylesheet";
    case 3: return "script";
    case 4: return "image";
    case 5: return "font";
    case 13: return "xmlhttprequest";
    default: return "other";
  }
}

}  // namespace

LinoResourceRequestHandler::LinoResourceRequestHandler(
    std::string privacy_settings_json,
    std::string accept_language,
    bool enable_gpc,
    bool strip_link_trackers,
    std::string platform_version)
    : privacy_settings_json_(std::move(privacy_settings_json)),
      accept_language_(std::move(accept_language)),
      enable_gpc_(enable_gpc),
      strip_link_trackers_(strip_link_trackers),
      platform_version_(std::move(platform_version)) {}

cef_return_value_t LinoResourceRequestHandler::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> /*frame*/,
    CefRefPtr<CefRequest> request,
    void* /*callback*/) {
  if (!request) return RV_CONTINUE;

  const std::string req_url = request->GetURL();
  const std::string first_party = request->GetFirstPartyForCookies();
  const char* rtype = ResourceTypeName(request->GetResourceType());

  // 1. adblock-rust network blocking
  if (lino_core_should_block_url(
          req_url.c_str(),
          first_party.c_str(),
          rtype,
          privacy_settings_json_.c_str())) {
    return RV_CANCEL;
  }

  // 2. Link Tracking Protection (strip fbclid/gclid/utm_* on main_frame)
  if (strip_link_trackers_ && request->GetResourceType() == 0) {
    if (char* sanitized = lino_core_sanitize_url(req_url.c_str())) {
      request->SetURL(sanitized);
      lino_core_string_free(sanitized);
    }
  }

  // 3. Enforce Global Privacy Control, Space Accept-Language & coherent Sec-CH-UA headers
  CefRequest::HeaderMap headers;
  request->GetHeaderMap(headers);
  if (enable_gpc_) {
    headers.erase("Sec-GPC");
    headers.emplace("Sec-GPC", "1");
  }
  if (!accept_language_.empty()) {
    headers.erase("Accept-Language");
    headers.emplace("Accept-Language", accept_language_);
  }
  if (!platform_version_.empty()) {
    headers.erase("Sec-CH-UA");
    headers.emplace("Sec-CH-UA", "\"Not.A/Brand\";v=\"99\", \"Chromium\";v=\"136\", \"Google Chrome\";v=\"136\"");
    headers.erase("Sec-CH-UA-Mobile");
    headers.emplace("Sec-CH-UA-Mobile", "?0");
    headers.erase("Sec-CH-UA-Platform");
    headers.emplace("Sec-CH-UA-Platform", "\"Windows\"");
    headers.erase("Sec-CH-UA-Platform-Version");
    headers.emplace("Sec-CH-UA-Platform-Version", "\"" + platform_version_ + "\"");
  }
  request->SetHeaderMap(headers);

  return RV_CONTINUE;
}

}  // namespace lino
