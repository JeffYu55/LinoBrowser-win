#include "lino_kernel_config.h"

#include <algorithm>
#include <array>
#include <cctype>

namespace lino::kernel {

namespace {

std::string ToLowerAscii(std::string_view input) {
  std::string out(input.size(), '\0');
  std::transform(input.begin(), input.end(), out.begin(), [](unsigned char c) {
    return static_cast<char>(std::tolower(c));
  });
  return out;
}

bool EndsWithDomain(std::string_view host, std::string_view suffix) {
  if (host == suffix) return true;
  if (host.size() <= suffix.size()) return false;
  const size_t pos = host.size() - suffix.size();
  return host[pos - 1] == '.' && host.substr(pos) == suffix;
}

uint64_t SplitMix64(uint64_t& state) {
  uint64_t z = (state += 0x9e3779b97f4a7c15ULL);
  z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
  z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
  return z ^ (z >> 31);
}

constexpr std::array<std::string_view, 26> kWindowsBaselineFonts = {
    "arial",
    "arial black",
    "bahnschrift",
    "calibri",
    "cambria",
    "cambria math",
    "candara",
    "comic sans ms",
    "consolas",
    "constantia",
    "corbel",
    "courier new",
    "franklin gothic medium",
    "georgia",
    "impact",
    "lucida console",
    "lucida sans unicode",
    "microsoft sans serif",
    "palatino linotype",
    "segoe print",
    "segoe script",
    "segoe ui",
    "segoe ui emoji",
    "segoe ui symbol",
    "tahoma",
    "times new roman",
};

constexpr std::array<std::string_view, 12> kWindowsBaselineFontsExtra = {
    "trebuchet ms",
    "verdana",
    "webdings",
    "wingdings",
    "segoe ui variable",
    "segoe fluent icons",
    "cascadia mono",
    "cascadia code",
    "sans-serif",
    "serif",
    "monospace",
    "system-ui",
};

constexpr std::array<std::string_view, 10> kWindowsCjkSystemFonts = {
    "microsoft yahei",
    "microsoft yahei ui",
    "simsun",
    "nsimsun",
    "simhei",
    "dengxian",
    "microsoft jhenghei",
    "yu gothic",
    "meiryo",
    "malgun gothic",
};

}  // namespace

bool IsChallengeExemptHost(std::string_view hostname, std::string_view pathname) {
  const std::string host = ToLowerAscii(hostname);
  const std::string path = ToLowerAscii(pathname);

  if (host == "www.google.com" && path.rfind("/recaptcha/", 0) == 0) {
    return true;
  }

  constexpr std::array<std::string_view, 8> kExempt = {
      "challenges.cloudflare.com",
      "hcaptcha.com",
      "recaptcha.net",
      "arkoselabs.com",
      "funcaptcha.com",
      "geetest.com",
      "captcha-delivery.com",
      "awswaf.com",
  };
  for (const auto& domain : kExempt) {
    if (EndsWithDomain(host, domain)) return true;
  }
  return false;
}

bool IsFontAllowed(std::string_view family_name, const SpaceKernelConfig& cfg) {
  if (!cfg.isolation_enabled || !cfg.font_isolation_enabled) {
    return true;
  }
  const std::string lower = ToLowerAscii(family_name);
  for (const auto& f : kWindowsBaselineFonts) {
    if (lower == f) return true;
  }
  for (const auto& f : kWindowsBaselineFontsExtra) {
    if (lower == f) return true;
  }
  if (cfg.allow_cjk_system_fonts) {
    for (const auto& f : kWindowsCjkSystemFonts) {
      if (lower == f) return true;
    }
  }
  return false;
}

uint64_t DeriveOriginSeed(uint32_t fp_seed, std::string_view etld_plus_one) {
  uint64_t h = 0xcbf29ce484222325ULL ^ static_cast<uint64_t>(fp_seed);
  for (unsigned char c : etld_plus_one) {
    h ^= static_cast<uint64_t>(std::tolower(c));
    h *= 0x100000001b3ULL;
  }
  return h == 0 ? 1ULL : h;
}

void FarbleRgbaBuffer(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  if (!rgba || width == 0 || height == 0 || fp_seed == 0) return;

  uint64_t state = DeriveOriginSeed(fp_seed, etld_plus_one);
  const size_t total_pixels = width * height;
  // Deterministic sparse perturbation on opaque pixels so visual output stays identical
  // while Canvas hash diverges cleanly across Spaces.
  const size_t stride = std::max<size_t>(1, total_pixels / 64);
  for (size_t idx = 0; idx < total_pixels; idx += stride) {
    uint8_t* px = rgba + idx * 4;
    if (px[3] < 240) continue;  // Skip transparent / anti-aliased alpha edges
    const uint64_t r = SplitMix64(state);
    const size_t channel = static_cast<size_t>(r % 3);
    const int delta = (r & 0x8) ? 1 : -1;
    const int updated = static_cast<int>(px[channel]) + delta;
    if (updated >= 0 && updated <= 255) {
      px[channel] = static_cast<uint8_t>(updated);
    }
  }
}

void FarbleAudioChannel(
    float* samples,
    size_t count,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  if (!samples || count == 0 || fp_seed == 0) return;

  uint64_t state = DeriveOriginSeed(fp_seed ^ 0xA5A55A5Au, etld_plus_one);
  constexpr size_t kBucket = 64;
  constexpr float kNoiseAmp = 0.0000152587890625f;  // 2^-16, matching macOS Lino
  for (size_t i = 0; i < count; i += kBucket) {
    if (samples[i] == 0.0f) continue;
    const uint64_t r = SplitMix64(state);
    const float sign = (r & 1ULL) ? 1.0f : -1.0f;
    samples[i] += sign * kNoiseAmp;
  }
}

}  // namespace lino::kernel
