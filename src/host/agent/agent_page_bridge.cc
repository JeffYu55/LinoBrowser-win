#include "agent/agent_page_bridge.h"

#include <fstream>
#include <sstream>

namespace lino {

AgentPageBridge::AgentPageBridge(std::filesystem::path runtime_js_path)
    : runtime_js_path_(std::move(runtime_js_path)) {}

bool AgentPageBridge::LoadRuntimeScript() {
  std::ifstream ifs(runtime_js_path_, std::ios::binary);
  if (!ifs.is_open()) return false;
  std::ostringstream ss;
  ss << ifs.rdbuf();
  runtime_source_ = ss.str();
  return !runtime_source_.empty();
}

bool AgentPageBridge::InjectIntoFrame(CefRefPtr<CefFrame> frame) const {
  if (!frame || runtime_source_.empty()) return false;
  frame->ExecuteJavaScript(runtime_source_, "lino://internal/agent-runtime.js", 0);
  return true;
}

}  // namespace lino
