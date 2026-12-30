#include "lino_kernel_registry.h"

#include <charconv>
#include <shared_mutex>

namespace lino::kernel {

namespace {

bool FindJsonValueStart(std::string_view json, std::string_view key, size_t& out_pos) {
  const std::string needle = "\"" + std::string(key) + "\"";
  size_t pos = json.find(needle);
  if (pos == std::string_view::npos) return false;
  pos = json.find(':', pos + needle.size());
  if (pos == std::string_view::npos) return false;
  ++pos;
  while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\n' || json[pos] == '\r')) {
    ++pos;
  }
  out_pos = pos;
  return pos < json.size();
}

bool ExtractBool(std::string_view json, std::string_view key, bool fallback) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos)) return fallback;
  if (json.substr(pos, 4) == "true") return true;
  if (json.substr(pos, 5) == "false") return false;
  return fallback;
}

uint32_t ExtractUint32(std::string_view json, std::string_view key, uint32_t fallback) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos)) return fallback;
  uint32_t val = fallback;
  const char* begin = json.data() + pos;
  const char* end = json.data() + json.size();
  auto res = std::from_chars(begin, end, val);
  return (res.ec == std::errc{}) ? val : fallback;
}

std::string ExtractString(std::string_view json, std::string_view key) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos)) return "";
  if (json[pos] != '"') return "";
  ++pos;
  std::string out;
  while (pos < json.size()) {
    char c = json[pos++];
    if (c == '\\' && pos < json.size()) {
      char esc = json[pos++];
      switch (esc) {
        case '"': out.push_back('"'); break;
        case '\\': out.push_back('\\'); break;
        case '/': out.push_back('/'); break;
        case 'n': out.push_back('\n'); break;
        case 't': out.push_back('\t'); break;
        default: out.push_back(esc); break;
      }
    } else if (c == '"') {
      break;
    } else {
      out.push_back(c);
    }
  }
  return out;
}

}  // namespace

SpaceKernelConfig ParseSpaceKernelConfigJson(std::string_view json_str) {
  SpaceKernelConfig cfg;
  cfg.space_id = ExtractString(json_str, "spaceId");
  cfg.isolation_enabled = ExtractBool(json_str, "isolationEnabled", false);
  cfg.fp_seed = ExtractUint32(json_str, "fpSeed", 1);
  cfg.font_isolation_enabled = ExtractBool(json_str, "fontIsolationEnabled", true);
  cfg.allow_cjk_system_fonts = ExtractBool(json_str, "allowCjkSystemFonts", false);
  cfg.prevent_webrtc_leak = ExtractBool(json_str, "preventWebrtcLeak", true);
  cfg.enable_gpc = ExtractBool(json_str, "enableGpc", true);
  cfg.timezone_override = ExtractString(json_str, "timezoneOverride");
  cfg.accept_language = ExtractString(json_str, "acceptLanguage");
  cfg.webgl_vendor = ExtractString(json_str, "webglVendor");
  cfg.webgl_renderer = ExtractString(json_str, "webglRenderer");
  cfg.hardware_concurrency = ExtractUint32(json_str, "hardwareConcurrency", 0);
  cfg.device_memory = ExtractUint32(json_str, "deviceMemory", 0);
  return cfg;
}

struct KernelConfigRegistry::Impl {
  mutable std::shared_mutex mu;
  std::shared_ptr<const SpaceKernelConfig> current = std::make_shared<SpaceKernelConfig>();
};

KernelConfigRegistry::KernelConfigRegistry() : impl_(std::make_unique<Impl>()) {}

KernelConfigRegistry& KernelConfigRegistry::Instance() {
  static KernelConfigRegistry instance;
  return instance;
}

void KernelConfigRegistry::SetActiveConfig(SpaceKernelConfig config) {
  auto next = std::make_shared<const SpaceKernelConfig>(std::move(config));
  std::unique_lock lock(impl_->mu);
  impl_->current = std::move(next);
}

void KernelConfigRegistry::SetActiveConfigFromJson(std::string_view json_str) {
  SetActiveConfig(ParseSpaceKernelConfigJson(json_str));
}

std::shared_ptr<const SpaceKernelConfig> KernelConfigRegistry::GetActiveConfig() const {
  std::shared_lock lock(impl_->mu);
  return impl_->current;
}

}  // namespace lino::kernel
