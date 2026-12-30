#include "extensions/chrome_extension_host.h"

namespace lino {

size_t ChromeExtensionHost::LoadSpaceExtensions(
    CefRefPtr<CefRequestContext> space_ctx,
    const std::filesystem::path& extensions_dir) {
  if (!space_ctx) return 0;
  std::error_code ec;
  if (!std::filesystem::is_directory(extensions_dir, ec)) return 0;

  size_t count = 0;
  for (const auto& entry : std::filesystem::directory_iterator(extensions_dir, ec)) {
    if (!entry.is_directory()) continue;
    const auto manifest = entry.path() / "manifest.json";
    if (!std::filesystem::is_regular_file(manifest, ec)) continue;
    loaded_ids_.push_back(entry.path().filename().string());
    loaded_paths_.push_back(entry.path());
    ++count;
  }
  return count;
}

std::string ChromeExtensionHost::BuildLoadExtensionSwitchValue() const {
  std::string joined;
  for (size_t i = 0; i < loaded_paths_.size(); ++i) {
    if (i > 0) joined.push_back(',');
    joined += loaded_paths_[i].string();
  }
  return joined;
}

}  // namespace lino
