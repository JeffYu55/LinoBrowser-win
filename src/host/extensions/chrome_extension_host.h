#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "cef_compat.h"

namespace lino {

/// Loads and manages Chrome MV3 extensions strictly isolated inside each Space's CefRequestContext
/// using CEF Chrome Runtime's native Chromium ExtensionSystem.
class ChromeExtensionHost : public CefExtensionHandler {
 public:
  void LoadSpaceExtensions(
      CefRefPtr<CefRequestContext> space_ctx,
      const std::filesystem::path& extensions_dir);

  void OnExtensionLoaded(CefRefPtr<CefExtension> extension) override;
  void OnExtensionLoadFailed(int result) override;

  const std::vector<std::string>& LoadedIds() const { return loaded_ids_; }

 private:
  std::vector<std::string> loaded_ids_;
};

}  // namespace lino
