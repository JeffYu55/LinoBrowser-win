#pragma once

#include <filesystem>
#include <string>

#include "cef_compat.h"

namespace lino {

/// Loads and injects the verbatim macOS `agent-runtime.js` (1,965 lines, zero WebKit coupling)
/// into an isolated V8 world on target frames for `lino-agent` v2.2 observation and batched actions.
class AgentPageBridge {
 public:
  explicit AgentPageBridge(std::filesystem::path runtime_js_path);

  bool LoadRuntimeScript();
  bool InjectIntoFrame(CefRefPtr<CefFrame> frame) const;

 private:
  std::filesystem::path runtime_js_path_;
  std::string runtime_source_;
};

}  // namespace lino
