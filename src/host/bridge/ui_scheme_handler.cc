#include "bridge/ui_scheme_handler.h"

namespace lino {

UiSchemeResolver::UiSchemeResolver(std::filesystem::path ui_dist_root)
    : ui_dist_root_(std::move(ui_dist_root)) {}

std::filesystem::path UiSchemeResolver::ResolveAssetPath(const std::string& url_path) const {
  std::string rel = url_path;
  while (!rel.empty() && rel.front() == '/') rel.erase(rel.begin());
  if (rel.empty()) rel = "index.html";

  std::error_code ec;
  auto candidate = std::filesystem::weakly_canonical(ui_dist_root_ / rel, ec);
  auto root = std::filesystem::weakly_canonical(ui_dist_root_, ec);
  if (ec || candidate.string().find(root.string()) != 0) {
    return root / "index.html";
  }
  return candidate;
}

std::string UiSchemeResolver::MimeTypeForExtension(const std::string& ext) {
  if (ext == ".html") return "text/html; charset=utf-8";
  if (ext == ".js" || ext == ".mjs") return "application/javascript; charset=utf-8";
  if (ext == ".css") return "text/css; charset=utf-8";
  if (ext == ".svg") return "image/svg+xml";
  if (ext == ".png") return "image/png";
  if (ext == ".ico") return "image/x-icon";
  if (ext == ".json") return "application/json; charset=utf-8";
  return "application/octet-stream";
}

}  // namespace lino
