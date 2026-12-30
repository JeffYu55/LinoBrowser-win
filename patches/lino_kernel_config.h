#pragma once

#include <cstddef>
#include <cstdint>
#include <limits>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

namespace lino::kernel {

enum class WebGpuMode : uint8_t {
  MatchPreset = 0,
  Disabled = 1,
};

struct WebGlLimits {
  uint32_t max_texture_size = 16384;
  uint32_t max_cube_map_texture_size = 16384;
  uint32_t max_renderbuffer_size = 16384;
  uint32_t max_viewport_width = 32767;
  uint32_t max_viewport_height = 32767;
  uint32_t max_vertex_attribs = 16;
  uint32_t max_vertex_uniform_vectors = 4096;
  uint32_t max_fragment_uniform_vectors = 1024;
  uint32_t max_varying_vectors = 30;
  uint32_t max_combined_texture_image_units = 32;
  uint32_t max_vertex_texture_image_units = 16;
  uint32_t max_samples = 8;
};

struct ScreenMetrics {
  uint32_t width = 1920;
  uint32_t height = 1080;
  uint32_t taskbar_height = 48;
  uint32_t avail_left = 0;
  uint32_t avail_top = 0;
  uint32_t avail_width = 1920;
  uint32_t avail_height = 1032;
  double device_pixel_ratio = 1.0;
  uint32_t color_depth = 24;
  uint32_t pixel_depth = 24;
  bool is_p3_gamut = false;
  bool hdr_supported = false;
};

struct SpeechVoiceSpec {
  std::string name;
  std::string voice_uri;
  std::string lang;
  bool local_service = true;
  bool is_default = false;
};

struct VirtualMediaDevice {
  std::string kind;       // "audioinput" | "videoinput" | "audiooutput"
  std::string device_id;  // "default" | "communications" | 64-hex SHA-256 style ID
  std::string group_id;   // 64-hex SHA-256 style ID shared across physical unit
  std::string label;      // "" before getUserMedia grant (matches stock Chrome)
};

struct WebGpuAdapterProfile {
  bool available = true;
  std::string vendor;        // "nvidia" | "intel" | "amd"
  std::string architecture;  // "ada-lovelace" | "ampere" | "gen-12lp" | "xe-lpg" | "rdna-3" | "gen-9"
  std::string device;        // "" on stock Chrome without developer flags
  std::string description;   // "" on stock Chrome without developer flags
  uint32_t max_texture_dimension_2d = 16384;
  uint64_t max_buffer_size = 2147483648ULL;
};

struct PerturbedDomRect {
  double x = 0.0;
  double y = 0.0;
  double width = 0.0;
  double height = 0.0;
  double top = 0.0;
  double right = 0.0;
  double bottom = 0.0;
  double left = 0.0;
};

struct BatteryState {
  bool charging = true;
  double charging_time = 0.0;
  double discharging_time = std::numeric_limits<double>::infinity();
  double level = 1.0;
};

struct UaClientHintsHeaders {
  std::string sec_ch_ua;
  std::string sec_ch_ua_full_version_list;
  std::string sec_ch_ua_mobile;
  std::string sec_ch_ua_platform;
  std::string sec_ch_ua_platform_version;
  std::string sec_ch_ua_arch;
  std::string sec_ch_ua_bitness;
  std::string sec_ch_ua_model;
  std::string sec_ch_ua_wow64;
};

/// Complete 14-dimension per-Space kernel isolation config injected into Blink/Content/DirectWrite.
struct SpaceKernelConfig {
  std::string space_id;
  bool isolation_enabled = false;
  uint32_t fp_seed = 1;
  bool is_windows_11 = true;
  bool font_isolation_enabled = true;
  bool allow_cjk_system_fonts = false;
  /// "western" | "zh-CN" | "zh-TW" | "ja-JP" | "ko-KR" | "all-cjk"
  std::string regional_font_pack = "western";
  bool client_rects_farbling_enabled = true;
  bool prevent_webrtc_leak = true;
  bool disable_dns_prefetch = true;
  bool hide_automation_webdriver = true;
  bool enable_gpc = true;
  std::string timezone_override;
  std::vector<std::string> languages;
  std::string accept_language;
  std::string user_agent;
  std::string platform_version = "15.0.0";
  std::string chrome_major = "159";
  std::string chrome_full_version = "159.0.8154.113";
  uint32_t hardware_concurrency = 0;
  uint32_t device_memory = 0;
  uint32_t max_touch_points = 0;
  bool has_battery = false;
  bool has_webcam = true;
  bool media_devices_spoof_enabled = true;
  uint64_t storage_quota_bytes = 512ULL * 1024 * 1024 * 1024;
  std::string webgl_vendor;
  std::string webgl_renderer;
  WebGlLimits webgl_limits;
  WebGpuMode webgpu_mode = WebGpuMode::MatchPreset;
  std::string webgpu_vendor = "nvidia";
  std::string webgpu_architecture = "ada-lovelace";
  bool has_screen_override = false;
  ScreenMetrics screen;
  std::vector<SpeechVoiceSpec> speech_voices;
};

// 1. Human-verification challenge frame exemption
bool IsChallengeExemptHost(std::string_view hostname, std::string_view pathname = "");

// 2. OS-version (Win10 vs Win11) & regional-pack aware DirectWrite font filter
bool IsFontAllowed(std::string_view family_name, const SpaceKernelConfig& cfg);

// 3. Deterministic 64-bit origin seed derivation
uint64_t DeriveOriginSeed(uint32_t fp_seed, std::string_view etld_plus_one, uint32_t domain_salt = 0);

// 4. Edge-aware spatial-coherent Canvas 2D / OffscreenCanvas RGBA farbling
//    Leaves uniform solid-fill regions 100% untouched while perturbing glyph/edge transitions.
void FarbleRgbaBuffer(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

// 5. WebGL 1/2 parameter spoofing & 3D readPixels farbling
std::optional<std::string> QueryWebGlStringParameter(uint32_t pname, const SpaceKernelConfig& cfg);
std::optional<int32_t> QueryWebGlIntParameter(uint32_t pname, const SpaceKernelConfig& cfg);
bool QueryWebGlViewportDims(uint32_t pname, const SpaceKernelConfig& cfg, int32_t out_dims[2]);
void FarbleWebGlReadPixels(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

// 6. WebGPU coherent adapter & limits profile
WebGpuAdapterProfile ResolveWebGpuAdapterProfile(const SpaceKernelConfig& cfg);

// 7. OfflineAudioContext & RealtimeAnalyser deterministic micro-farbling
void FarbleAudioChannel(
    float* samples,
    size_t count,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

// 8. Geometric-invariant-preserving DOMRect & TextMetrics subpixel perturbation
PerturbedDomRect PerturbDomRect(
    double x,
    double y,
    double width,
    double height,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

double PerturbTextMetricsWidth(
    double raw_width,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

// 9. Coherent Screen + CSS MediaValues metrics
ScreenMetrics ResolveScreenMetrics(const SpaceKernelConfig& cfg);

// 10. Locale-matched Windows SAPI speechSynthesis voices
std::vector<SpeechVoiceSpec> ResolveSpeechVoices(const SpaceKernelConfig& cfg);

// 11. Deterministic virtual mediaDevices topology (with Windows "default" & "communications" IDs)
std::vector<VirtualMediaDevice> BuildVirtualMediaDevices(
    const SpaceKernelConfig& cfg,
    std::string_view etld_plus_one,
    bool permission_granted = false);

// 12. High-entropy User-Agent Client Hints & webdriver stealth
UaClientHintsHeaders BuildUserAgentClientHints(const SpaceKernelConfig& cfg);
bool ShouldHideAutomationWebdriver(const SpaceKernelConfig& cfg);

// 13. Anti-incognito deterministic storage quota & battery coherence
uint64_t ResolveStorageQuotaBytes(const SpaceKernelConfig& cfg, std::string_view etld_plus_one);
BatteryState ResolveBatteryState(const SpaceKernelConfig& cfg);

}  // namespace lino::kernel
