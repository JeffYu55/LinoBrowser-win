#include "bridge/ui_scheme_handler.h"

#include <algorithm>
#include <cctype>

namespace lino {

namespace {

std::string ToLowerAscii(std::string s) {
  std::transform(s.begin(), s.end(), s.begin(), [](unsigned char ch) {
    return static_cast<char>(std::tolower(ch));
  });
  return s;
}

}  // namespace

UiSchemeResolver::UiSchemeResolver(std::filesystem::path ui_dist_root)
    : ui_dist_root_(std::move(ui_dist_root)) {}

std::filesystem::path UiSchemeResolver::ResolveAssetPath(const std::string& url_path) const {
  std::string rel = url_path;
  const auto cut = rel.find_first_of("?#");
  if (cut != std::string::npos) {
    rel.erase(cut);
  }
  while (!rel.empty() && rel.front() == '/') rel.erase(rel.begin());
  if (rel.empty()) rel = "index.html";

  std::error_code ec;
  auto root = std::filesystem::weakly_canonical(ui_dist_root_, ec);
  if (ec) {
    return ui_dist_root_ / "index.html";
  }
  auto candidate = std::filesystem::weakly_canonical(root / rel, ec);
  if (ec) {
    return root / "index.html";
  }

  const auto root_str = root.wstring();
  const auto cand_str = candidate.wstring();
  const bool inside_root =
      cand_str.size() >= root_str.size() &&
      cand_str.compare(0, root_str.size(), root_str) == 0 &&
      (cand_str.size() == root_str.size() ||
       cand_str[root_str.size()] == L'\\' ||
       cand_str[root_str.size()] == L'/');

  if (!inside_root || std::filesystem::is_directory(candidate, ec) ||
      !std::filesystem::exists(candidate, ec)) {
    return root / "index.html";
  }
  return candidate;
}

std::string UiSchemeResolver::MimeTypeForExtension(const std::string& ext) {
  const std::string lower = ToLowerAscii(ext);
  if (lower == ".html" || lower == ".htm") return "text/html";
  if (lower == ".js" || lower == ".mjs") return "application/javascript";
  if (lower == ".css") return "text/css";
  if (lower == ".svg") return "image/svg+xml";
  if (lower == ".png") return "image/png";
  if (lower == ".jpg" || lower == ".jpeg") return "image/jpeg";
  if (lower == ".webp") return "image/webp";
  if (lower == ".woff2") return "font/woff2";
  if (lower == ".woff") return "font/woff";
  if (lower == ".ico") return "image/x-icon";
  if (lower == ".json") return "application/json";
  return "application/octet-stream";
}

std::string UiSchemeResolver::CharsetForExtension(const std::string& ext) {
  const std::string lower = ToLowerAscii(ext);
  if (lower == ".html" || lower == ".htm" || lower == ".js" || lower == ".mjs" ||
      lower == ".css" || lower == ".svg" || lower == ".json") {
    return "utf-8";
  }
  return "";
}

}  // namespace lino
