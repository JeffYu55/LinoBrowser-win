#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "cef_compat.h"

namespace lino {

/// Manages loading and injecting bundled WebScripts (`duckduckgo-autofill.js`, `mark.js`,
/// `extended-css.min.js`) as well as per-Space Userscripts into target CEF frames.
class PageScriptInjector {
 public:
  explicit PageScriptInjector(std::filesystem::path resources_dir);

  bool PreloadBundledScripts();
  void InjectAutofill(CefRefPtr<CefFrame> frame) const;
  void InjectUserscripts(CefRefPtr<CefFrame> frame, const std::vector<std::string>& scripts) const;

 private:
  std::filesystem::path resources_dir_;
  std::string autofill_js_;
  std::string extended_css_js_;
  std::string mark_js_;
};

}  // namespace lino
