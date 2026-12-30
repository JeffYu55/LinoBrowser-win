#pragma once

#include <filesystem>
#include <string>

namespace lino {

/// Resolves `lino://ui/<path>` requests safely inside the bundled React UI directory.
class UiSchemeResolver {
 public:
  explicit UiSchemeResolver(std::filesystem::path ui_dist_root);

  std::filesystem::path ResolveAssetPath(const std::string& url_path) const;
  static std::string MimeTypeForExtension(const std::string& ext);

 private:
  std::filesystem::path ui_dist_root_;
};

}  // namespace lino
