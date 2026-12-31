#include "network/lino_resource_handler.h"

#include <array>
#include <cstdlib>

#include "bridge/lino_core_ffi.h"

namespace lino {

namespace {

std::string BuildDynamicGreaseSecChUa(const std::string& major_str) {
  static constexpr std::array<char, 11> kGreasyChars = {
      ' ', '(', ':', '-', '.', '/', ')', ';', '=', '?', '_'};
  static constexpr std::array<const char*, 3> kGreasyVersions = {"8", "99", "24"};
  static constexpr std::array<std::array<size_t, 3>, 6> kOrders = {{
      {0, 1, 2}, {0, 2, 1}, {1, 0, 2}, {1, 2, 0}, {2, 0, 1}, {2, 1, 0}
  }};
  const std::string major = major_str.empty() ? "159" : major_str;
  const size_t parsed = static_cast<size_t>(std::strtoul(major.c_str(), nullptr, 10));
  const size_t seed = (parsed == 0) ? 159u : parsed;
  std::string grease_brand = "Not";
  grease_brand.push_back(kGreasyChars[seed % kGreasyChars.size()]);
  grease_brand.push_back('A');
  grease_brand.push_back(kGreasyChars[(seed + 1) % kGreasyChars.size()]);
  grease_brand += "Brand";
  const std::string grease_ver = kGreasyVersions[seed % kGreasyVersions.size()];
  const std::array<std::string, 3> brands = {
      "\"" + grease_brand + "\";v=\"" + grease_ver + "\"",
      "\"Chromium\";v=\"" + major + "\"",
      "\"Google Chrome\";v=\"" + major + "\"",
  };
  const auto& order = kOrders[seed % kOrders.size()];
  return brands[order[0]] + ", " + brands[order[1]] + ", " + brands[order[2]];
}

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
    std::string platform_version,
    std::string chrome_major)
    : privacy_settings_json_(std::move(privacy_settings_json)),
      accept_language_(std::move(accept_language)),
      enable_gpc_(enable_gpc),
      strip_link_trackers_(strip_link_trackers),
      platform_version_(std::move(platform_version)),
      chrome_major_(std::move(chrome_major)) {}

CefResourceRequestHandler::ReturnValue LinoResourceRequestHandler::OnBeforeResourceLoad(
    CefRefPtr<CefBrowser> /*browser*/,
    CefRefPtr<CefFrame> /*frame*/,
    CefRefPtr<CefRequest> request,
    CefRefPtr<CefCallback> /*callback*/) {
  if (!request) return RV_CONTINUE;

  const std::string req_url = ToStdString(request->GetURL());
  if (req_url.rfind("lino://", 0) == 0 ||
      req_url.rfind("chrome://", 0) == 0 ||
      req_url.rfind("devtools://", 0) == 0 ||
      req_url.rfind("about:", 0) == 0 ||
      req_url.rfind("data:", 0) == 0) {
    return RV_CONTINUE;
  }
  const std::string first_party = ToStdString(request->GetFirstPartyForCookies());
  const char* rtype = ResourceTypeName(static_cast<int>(request->GetResourceType()));

  // 1. adblock-rust network blocking
  if (lino_core_should_block_url(
          req_url.c_str(),
          first_party.c_str(),
          rtype,
          privacy_settings_json_.c_str())) {
    return RV_CANCEL;
  }

  // 2. Link Tracking Protection (strip fbclid/gclid/utm_* on main_frame)
  if (strip_link_trackers_ && static_cast<int>(request->GetResourceType()) == 0) {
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
    headers.emplace("Sec-CH-UA", BuildDynamicGreaseSecChUa(chrome_major_));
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
