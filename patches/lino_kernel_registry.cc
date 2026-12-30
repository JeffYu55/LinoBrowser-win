#include "lino_kernel_registry.h"

#include <charconv>
#include <cstdlib>
#include <shared_mutex>
#include <unordered_map>

namespace lino::kernel {

namespace {

thread_local bool g_has_thread_space_override = false;
thread_local std::string g_thread_space_id;

bool FindJsonValueStart(std::string_view json, std::string_view key, size_t& out_pos) {
  const std::string needle = "\"" + std::string(key) + "\"";
  size_t search_from = 0;
  while (search_from < json.size()) {
    size_t pos = json.find(needle, search_from);
    if (pos == std::string_view::npos) return false;
    size_t colon = pos + needle.size();
    while (colon < json.size() && (json[colon] == ' ' || json[colon] == '\t')) ++colon;
    if (colon < json.size() && json[colon] == ':') {
      size_t val = colon + 1;
      while (val < json.size() &&
             (json[val] == ' ' || json[val] == '\t' || json[val] == '\n' || json[val] == '\r')) {
        ++val;
      }
      out_pos = val;
      return val < json.size();
    }
    search_from = pos + needle.size();
  }
  return false;
}

std::string_view ExtractBalancedBlock(std::string_view json, std::string_view key, char open_ch, char close_ch) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos) || json[pos] != open_ch) {
    return {};
  }
  int depth = 0;
  bool in_str = false;
  for (size_t i = pos; i < json.size(); ++i) {
    char c = json[i];
    if (in_str) {
      if (c == '\\' && i + 1 < json.size()) {
        ++i;
      } else if (c == '"') {
        in_str = false;
      }
      continue;
    }
    if (c == '"') {
      in_str = true;
    } else if (c == open_ch) {
      ++depth;
    } else if (c == close_ch) {
      --depth;
      if (depth == 0) {
        return json.substr(pos, i - pos + 1);
      }
    }
  }
  return {};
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
  auto res = std::from_chars(json.data() + pos, json.data() + json.size(), val);
  return (res.ec == std::errc{}) ? val : fallback;
}

uint64_t ExtractUint64(std::string_view json, std::string_view key, uint64_t fallback) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos)) return fallback;
  uint64_t val = fallback;
  auto res = std::from_chars(json.data() + pos, json.data() + json.size(), val);
  return (res.ec == std::errc{}) ? val : fallback;
}

double ExtractDouble(std::string_view json, std::string_view key, double fallback) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos)) return fallback;
  std::string num_buf;
  while (pos < json.size()) {
    char c = json[pos];
    if ((c >= '0' && c <= '9') || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E') {
      num_buf.push_back(c);
      ++pos;
    } else {
      break;
    }
  }
  if (num_buf.empty()) return fallback;
  char* end_ptr = nullptr;
  double v = std::strtod(num_buf.c_str(), &end_ptr);
  return (end_ptr != num_buf.c_str()) ? v : fallback;
}

std::string ParseQuotedAt(std::string_view json, size_t& pos) {
  if (pos >= json.size() || json[pos] != '"') return "";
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

std::string ExtractString(std::string_view json, std::string_view key) {
  size_t pos = 0;
  if (!FindJsonValueStart(json, key, pos) || json[pos] != '"') return "";
  return ParseQuotedAt(json, pos);
}

std::vector<std::string> ExtractStringArray(std::string_view json, std::string_view key) {
  std::vector<std::string> out;
  std::string_view arr = ExtractBalancedBlock(json, key, '[', ']');
  if (arr.empty()) return out;
  size_t i = 1;
  while (i < arr.size()) {
    if (arr[i] == '"') {
      out.push_back(ParseQuotedAt(arr, i));
    } else {
      ++i;
    }
  }
  return out;
}

std::vector<SpeechVoiceSpec> ExtractSpeechVoices(std::string_view json) {
  std::vector<SpeechVoiceSpec> voices;
  std::string_view arr = ExtractBalancedBlock(json, "speechVoices", '[', ']');
  if (arr.empty()) return voices;

  size_t pos = 0;
  while (pos < arr.size()) {
    size_t obj_start = arr.find('{', pos);
    if (obj_start == std::string_view::npos) break;
    int depth = 0;
    bool in_str = false;
    size_t obj_end = obj_start;
    for (size_t i = obj_start; i < arr.size(); ++i) {
      char c = arr[i];
      if (in_str) {
        if (c == '\\' && i + 1 < arr.size()) ++i;
        else if (c == '"') in_str = false;
        continue;
      }
      if (c == '"') in_str = true;
      else if (c == '{') ++depth;
      else if (c == '}') {
        --depth;
        if (depth == 0) {
          obj_end = i;
          break;
        }
      }
    }
    if (obj_end <= obj_start) break;
    std::string_view item = arr.substr(obj_start, obj_end - obj_start + 1);
    SpeechVoiceSpec v;
    v.name = ExtractString(item, "name");
    v.voice_uri = ExtractString(item, "voiceUri");
    if (v.voice_uri.empty()) v.voice_uri = v.name;
    v.lang = ExtractString(item, "lang");
    v.local_service = ExtractBool(item, "localService", true);
    v.is_default = ExtractBool(item, "isDefault", false);
    if (!v.name.empty()) {
      voices.push_back(std::move(v));
    }
    pos = obj_end + 1;
  }
  return voices;
}

}  // namespace

SpaceKernelConfig ParseSpaceKernelConfigJson(std::string_view json_str) {
  SpaceKernelConfig cfg;
  cfg.space_id = ExtractString(json_str, "spaceId");
  cfg.isolation_enabled = ExtractBool(json_str, "isolationEnabled", false);
  cfg.fp_seed = ExtractUint32(json_str, "fpSeed", 1);
  cfg.is_windows_11 = ExtractBool(json_str, "isWindows11", true);
  cfg.font_isolation_enabled = ExtractBool(json_str, "fontIsolationEnabled", true);
  cfg.allow_cjk_system_fonts = ExtractBool(json_str, "allowCjkSystemFonts", false);
  cfg.regional_font_pack = ExtractString(json_str, "regionalFontPack");
  if (cfg.regional_font_pack.empty()) {
    cfg.regional_font_pack = cfg.allow_cjk_system_fonts ? "all-cjk" : "western";
  }
  cfg.client_rects_farbling_enabled = ExtractBool(json_str, "clientRectsFarblingEnabled", true);
  cfg.prevent_webrtc_leak = ExtractBool(json_str, "preventWebrtcLeak", true);
  cfg.disable_dns_prefetch = ExtractBool(json_str, "disableDnsPrefetch", true);
  cfg.hide_automation_webdriver = ExtractBool(json_str, "hideAutomationWebdriver", true);
  cfg.enable_gpc = ExtractBool(json_str, "enableGpc", true);
  cfg.timezone_override = ExtractString(json_str, "timezoneOverride");
  cfg.languages = ExtractStringArray(json_str, "languages");
  cfg.accept_language = ExtractString(json_str, "acceptLanguage");
  cfg.user_agent = ExtractString(json_str, "userAgent");
  const std::string plat_ver = ExtractString(json_str, "platformVersion");
  if (!plat_ver.empty()) cfg.platform_version = plat_ver;
  const std::string c_major = ExtractString(json_str, "chromeMajor");
  if (!c_major.empty()) cfg.chrome_major = c_major;
  const std::string c_full = ExtractString(json_str, "chromeFullVersion");
  if (!c_full.empty()) cfg.chrome_full_version = c_full;
  cfg.hardware_concurrency = ExtractUint32(json_str, "hardwareConcurrency", 0);
  cfg.device_memory = ExtractUint32(json_str, "deviceMemory", 0);
  cfg.max_touch_points = ExtractUint32(json_str, "maxTouchPoints", 0);
  cfg.has_battery = ExtractBool(json_str, "hasBattery", false);
  cfg.has_webcam = ExtractBool(json_str, "hasWebcam", true);
  cfg.media_devices_spoof_enabled = ExtractBool(json_str, "mediaDevicesSpoofEnabled", true);
  cfg.storage_quota_bytes = ExtractUint64(json_str, "storageQuotaBytes", cfg.storage_quota_bytes);
  cfg.webgl_vendor = ExtractString(json_str, "webglVendor");
  cfg.webgl_renderer = ExtractString(json_str, "webglRenderer");

  std::string_view lim_obj = ExtractBalancedBlock(json_str, "webglLimits", '{', '}');
  if (!lim_obj.empty()) {
    cfg.webgl_limits.max_texture_size = ExtractUint32(lim_obj, "maxTextureSize", 16384);
    cfg.webgl_limits.max_cube_map_texture_size = ExtractUint32(lim_obj, "maxCubeMapTextureSize", 16384);
    cfg.webgl_limits.max_renderbuffer_size = ExtractUint32(lim_obj, "maxRenderbufferSize", 16384);
    cfg.webgl_limits.max_viewport_width = ExtractUint32(lim_obj, "maxViewportWidth", 32767);
    cfg.webgl_limits.max_viewport_height = ExtractUint32(lim_obj, "maxViewportHeight", 32767);
    cfg.webgl_limits.max_vertex_attribs = ExtractUint32(lim_obj, "maxVertexAttribs", 16);
    cfg.webgl_limits.max_vertex_uniform_vectors = ExtractUint32(lim_obj, "maxVertexUniformVectors", 4096);
    cfg.webgl_limits.max_fragment_uniform_vectors = ExtractUint32(lim_obj, "maxFragmentUniformVectors", 1024);
    cfg.webgl_limits.max_varying_vectors = ExtractUint32(lim_obj, "maxVaryingVectors", 30);
    cfg.webgl_limits.max_combined_texture_image_units = ExtractUint32(lim_obj, "maxCombinedTextureImageUnits", 32);
    cfg.webgl_limits.max_vertex_texture_image_units = ExtractUint32(lim_obj, "maxVertexTextureImageUnits", 16);
    cfg.webgl_limits.max_samples = ExtractUint32(lim_obj, "maxSamples", 8);
  }

  const std::string gpu_mode = ExtractString(json_str, "webgpuMode");
  cfg.webgpu_mode = (gpu_mode == "disabled") ? WebGpuMode::Disabled : WebGpuMode::MatchPreset;
  const std::string wgpu_vendor = ExtractString(json_str, "webgpuVendor");
  if (!wgpu_vendor.empty()) cfg.webgpu_vendor = wgpu_vendor;
  const std::string wgpu_arch = ExtractString(json_str, "webgpuArchitecture");
  if (!wgpu_arch.empty()) cfg.webgpu_architecture = wgpu_arch;

  std::string_view scr_obj = ExtractBalancedBlock(json_str, "screen", '{', '}');
  if (!scr_obj.empty()) {
    cfg.has_screen_override = true;
    cfg.screen.width = ExtractUint32(scr_obj, "width", 1920);
    cfg.screen.height = ExtractUint32(scr_obj, "height", 1080);
    cfg.screen.taskbar_height = ExtractUint32(scr_obj, "taskbarHeight", cfg.is_windows_11 ? 48 : 40);
    cfg.screen.device_pixel_ratio = ExtractDouble(scr_obj, "devicePixelRatio", 1.0);
    cfg.screen.color_depth = ExtractUint32(scr_obj, "colorDepth", 24);
    cfg.screen.pixel_depth = cfg.screen.color_depth;
    cfg.screen.is_p3_gamut = (ExtractString(scr_obj, "colorGamut") == "p3");
    cfg.screen.hdr_supported = ExtractBool(scr_obj, "hdrSupported", false);
    cfg.screen = ResolveScreenMetrics(cfg);
  }

  cfg.speech_voices = ExtractSpeechVoices(json_str);
  return cfg;
}

struct KernelConfigRegistry::Impl {
  mutable std::shared_mutex mu;
  std::unordered_map<std::string, std::shared_ptr<const SpaceKernelConfig>> by_space;
  std::string process_space_id;
  std::shared_ptr<const SpaceKernelConfig> fallback = std::make_shared<SpaceKernelConfig>();
};

KernelConfigRegistry::KernelConfigRegistry() : impl_(std::make_unique<Impl>()) {}

KernelConfigRegistry& KernelConfigRegistry::Instance() {
  static KernelConfigRegistry instance;
  return instance;
}

void KernelConfigRegistry::UpsertSpaceConfig(SpaceKernelConfig config) {
  std::string id = config.space_id.empty() ? "__default__" : config.space_id;
  auto ptr = std::make_shared<const SpaceKernelConfig>(std::move(config));
  std::unique_lock lock(impl_->mu);
  impl_->by_space[id] = std::move(ptr);
}

void KernelConfigRegistry::UpsertSpaceConfigFromJson(std::string_view json_str) {
  UpsertSpaceConfig(ParseSpaceKernelConfigJson(json_str));
}

void KernelConfigRegistry::RemoveSpaceConfig(std::string_view space_id) {
  std::unique_lock lock(impl_->mu);
  impl_->by_space.erase(std::string(space_id));
}

std::shared_ptr<const SpaceKernelConfig> KernelConfigRegistry::GetSpaceConfig(
    std::string_view space_id) const {
  std::shared_lock lock(impl_->mu);
  auto it = impl_->by_space.find(std::string(space_id));
  if (it != impl_->by_space.end()) return it->second;
  return impl_->fallback;
}

size_t KernelConfigRegistry::RegisteredSpaceCount() const {
  std::shared_lock lock(impl_->mu);
  return impl_->by_space.size();
}

void KernelConfigRegistry::BindProcessSpaceId(std::string space_id) {
  std::unique_lock lock(impl_->mu);
  impl_->process_space_id = std::move(space_id);
}

std::string KernelConfigRegistry::GetProcessSpaceId() const {
  std::shared_lock lock(impl_->mu);
  return impl_->process_space_id;
}

void KernelConfigRegistry::SetActiveConfig(SpaceKernelConfig config) {
  std::string id = config.space_id.empty() ? "__default__" : config.space_id;
  auto ptr = std::make_shared<const SpaceKernelConfig>(std::move(config));
  std::unique_lock lock(impl_->mu);
  impl_->by_space[id] = std::move(ptr);
  impl_->process_space_id = id;
}

void KernelConfigRegistry::SetActiveConfigFromJson(std::string_view json_str) {
  SetActiveConfig(ParseSpaceKernelConfigJson(json_str));
}

std::shared_ptr<const SpaceKernelConfig> KernelConfigRegistry::GetActiveConfig() const {
  std::shared_lock lock(impl_->mu);
  if (g_has_thread_space_override) {
    auto it = impl_->by_space.find(g_thread_space_id);
    if (it != impl_->by_space.end()) return it->second;
  }
  if (!impl_->process_space_id.empty()) {
    auto it = impl_->by_space.find(impl_->process_space_id);
    if (it != impl_->by_space.end()) return it->second;
  }
  return impl_->fallback;
}

ScopedThreadSpaceOverride::ScopedThreadSpaceOverride(std::string space_id)
    : previous_space_id_(g_thread_space_id), had_previous_(g_has_thread_space_override) {
  g_has_thread_space_override = true;
  g_thread_space_id = std::move(space_id);
}

ScopedThreadSpaceOverride::~ScopedThreadSpaceOverride() {
  g_has_thread_space_override = had_previous_;
  g_thread_space_id = std::move(previous_space_id_);
}

}  // namespace lino::kernel
