#include "extensions/chrome_extension_host.h"

namespace lino {

void ChromeExtensionHost::LoadSpaceExtensions(
    CefRefPtr<CefRequestContext> space_ctx,
    const std::filesystem::path& extensions_dir) {
  if (!space_ctx) return;
  std::error_code ec;
  if (!std::filesystem::is_directory(extensions_dir, ec)) return;

  for (const auto& entry : std::filesystem::directory_iterator(extensions_dir, ec)) {
    if (!entry.is_directory()) continue;
    const auto manifest = entry.path() / "manifest.json";
    if (!std::filesystem::is_regular_file(manifest, ec)) continue;
    space_ctx->LoadExtension(entry.path().string(), nullptr, nullptr);
  }
}

void ChromeExtensionHost::OnExtensionLoaded(CefRefPtr<CefExtension> extension) {
  if (extension) {
    loaded_ids_.push_back(extension->GetIdentifier());
  }
}

void ChromeExtensionHost::OnExtensionLoadFailed(int /*result*/) {}

}  // namespace lino
