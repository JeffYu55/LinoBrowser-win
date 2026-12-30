#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "cef_compat.h"

namespace lino {

/// Discovers and prepares unpacked Chrome MV3 extensions strictly isolated inside each Space's
/// extension directory (`%LOCALAPPDATA%\Lino\Spaces\<uuid>\Extensions`) for CEF Chrome-Style Runtime.
class ChromeExtensionHost {
 public:
  size_t LoadSpaceExtensions(
      CefRefPtr<CefRequestContext> space_ctx,
      const std::filesystem::path& extensions_dir);

  /// Formats the comma-separated Chromium `--load-extension` switch value for discovered MV3 extensions.
  std::string BuildLoadExtensionSwitchValue() const;

  const std::vector<std::string>& LoadedIds() const { return loaded_ids_; }
  const std::vector<std::filesystem::path>& LoadedPaths() const { return loaded_paths_; }

 private:
  std::vector<std::string> loaded_ids_;
  std::vector<std::filesystem::path> loaded_paths_;
};

}  // namespace lino
