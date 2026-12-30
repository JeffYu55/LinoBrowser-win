#pragma once

#include <cstdint>
#include <string>
#include <string_view>
#include <vector>

namespace lino::kernel {

/// Kernel-level per-Space isolation config injected into Blink/DirectWrite via patched CEF.
struct SpaceKernelConfig {
  std::string space_id;
  bool isolation_enabled = false;
  uint32_t fp_seed = 1;
  bool font_isolation_enabled = true;
  bool allow_cjk_system_fonts = false;
  bool prevent_webrtc_leak = true;
  bool enable_gpc = true;
  std::string timezone_override;
  std::string accept_language;
  std::string webgl_vendor;
  std::string webgl_renderer;
  uint32_t hardware_concurrency = 0;
  uint32_t device_memory = 0;
};

/// Returns true if the frame/ancestor host belongs to a human-verification challenge provider
/// (Cloudflare Turnstile, hCaptcha, reCAPTCHA, Arkose, GeeTest, AWS WAF) exempted from farbling.
bool IsChallengeExemptHost(std::string_view hostname, std::string_view pathname = "");

/// DirectWrite / Blink FontCache allowlist filter.
/// Hides all user-installed Windows fonts; keeps Windows baseline fonts and conditionally CJK fonts.
bool IsFontAllowed(std::string_view family_name, const SpaceKernelConfig& cfg);

/// Derives a deterministic 64-bit per-(Space, eTLD+1) farbling seed using SplitMix64.
uint64_t DeriveOriginSeed(uint32_t fp_seed, std::string_view etld_plus_one);

/// Applies deterministic opaque-edge LSB micro-farbling to an RGBA8888 canvas pixel buffer.
/// Completely invisible visually and undetectable via JS `Function.prototype.toString` checks.
void FarbleRgbaBuffer(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

/// Applies deterministic, idempotent micro-noise (±1e-6) to an OfflineAudioContext float buffer.
void FarbleAudioChannel(
    float* samples,
    size_t count,
    uint32_t fp_seed,
    std::string_view etld_plus_one);

}  // namespace lino::kernel
