#pragma once

#include <filesystem>
#include <string>

namespace lino {

/// Resolves `lino://ui/<path>` requests safely inside the bundled React UI directory.
class UiSchemeResolver {
 public:
  explicit UiSchemeResolver(std::filesystem::path ui_dist_root);

  std::filesystem::path ResolveAssetPath(const std::string& url_path) const;

  /// Returns the bare MIME type (without `; charset=...`) suitable for `CefResponse::SetMimeType`.
  static std::string MimeTypeForExtension(const std::string& ext);

  /// Returns the character encoding (e.g. `"utf-8"`) for text-based UI assets, or empty for binary.
  static std::string CharsetForExtension(const std::string& ext);

 private:
  std::filesystem::path ui_dist_root_;
};

}  // namespace lino
