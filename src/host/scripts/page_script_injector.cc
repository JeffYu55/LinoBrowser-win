#include "scripts/page_script_injector.h"

#include <fstream>
#include <sstream>

namespace lino {

namespace {

std::string ReadFileToString(const std::filesystem::path& path) {
  std::ifstream ifs(path, std::ios::binary);
  if (!ifs.is_open()) return "";
  std::ostringstream ss;
  ss << ifs.rdbuf();
  return ss.str();
}

}  // namespace

PageScriptInjector::PageScriptInjector(std::filesystem::path resources_dir)
    : resources_dir_(std::move(resources_dir)) {}

bool PageScriptInjector::PreloadBundledScripts() {
  autofill_js_ = ReadFileToString(resources_dir_ / "webscripts" / "duckduckgo-autofill.js");
  mark_js_ = ReadFileToString(resources_dir_ / "webscripts" / "mark.js");
  extended_css_js_ = ReadFileToString(resources_dir_ / "adblock" / "extended-css.min.js");
  return !autofill_js_.empty() && !mark_js_.empty();
}

void PageScriptInjector::InjectAutofill(CefRefPtr<CefFrame> frame) const {
  if (!frame || autofill_js_.empty()) return;
  frame->ExecuteJavaScript(autofill_js_, "lino://internal/duckduckgo-autofill.js", 0);
}

void PageScriptInjector::InjectUserscripts(
    CefRefPtr<CefFrame> frame,
    const std::vector<std::string>& scripts) const {
  if (!frame) return;
  for (size_t i = 0; i < scripts.size(); ++i) {
    if (!scripts[i].empty()) {
      frame->ExecuteJavaScript(
          scripts[i], "lino://userscript/" + std::to_string(i) + ".user.js", 0);
    }
  }
}

}  // namespace lino
