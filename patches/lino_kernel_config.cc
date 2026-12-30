#include "lino_kernel_config.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>
#include <cstdlib>
#include <cstring>

namespace lino::kernel {

namespace {

// Standard OpenGL / WebGL enum constants
constexpr uint32_t GL_MAX_TEXTURE_SIZE_ENUM = 0x0D33;
constexpr uint32_t GL_MAX_VIEWPORT_DIMS_ENUM = 0x0D3A;
constexpr uint32_t GL_MAX_RENDERBUFFER_SIZE_ENUM = 0x84E8;
constexpr uint32_t GL_MAX_CUBE_MAP_TEXTURE_SIZE_ENUM = 0x851C;
constexpr uint32_t GL_MAX_VERTEX_ATTRIBS_ENUM = 0x8869;
constexpr uint32_t GL_MAX_COMBINED_TEXTURE_IMAGE_UNITS_ENUM = 0x8B4D;
constexpr uint32_t GL_MAX_VERTEX_TEXTURE_IMAGE_UNITS_ENUM = 0x8B4C;
constexpr uint32_t GL_MAX_SAMPLES_ENUM = 0x8D57;
constexpr uint32_t GL_MAX_VERTEX_UNIFORM_VECTORS_ENUM = 0x8DFB;
constexpr uint32_t GL_MAX_VARYING_VECTORS_ENUM = 0x8DFC;
constexpr uint32_t GL_MAX_FRAGMENT_UNIFORM_VECTORS_ENUM = 0x8DFD;
constexpr uint32_t GL_UNMASKED_VENDOR_WEBGL_ENUM = 0x9245;
constexpr uint32_t GL_UNMASKED_RENDERER_WEBGL_ENUM = 0x9246;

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

std::string MakeDeterministicHex64(uint64_t seed_a, uint64_t seed_b) {
  static constexpr char kHex[] = "0123456789abcdef";
  uint64_t s = seed_a ^ (seed_b * 0x9e3779b97f4a7c15ULL);
  std::string out;
  out.reserve(64);
  for (int block = 0; block < 4; ++block) {
    uint64_t word = SplitMix64(s);
    for (int nib = 15; nib >= 0; --nib) {
      out.push_back(kHex[(word >> (nib * 4)) & 0xFULL]);
    }
  }
  return out;
}

// Common Windows 10 & Windows 11 shared core fonts
constexpr std::array<std::string_view, 35> kWinCoreFonts = {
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
    "ebrima",
    "franklin gothic medium",
    "gabriola",
    "gadugi",
    "georgia",
    "impact",
    "ink free",
    "javamese text",
    "leelawadee ui",
    "lucida console",
    "lucida sans unicode",
    "marlett",
    "microsoft himalaya",
    "microsoft new tai lue",
    "microsoft phagspa",
    "microsoft sans serif",
    "microsoft tai le",
    "microsoft yi baiti",
    "mongolian baiti",
    "mv boli",
    "myanmar text",
    "nirmala ui",
    "palatino linotype",
};

constexpr std::array<std::string_view, 18> kWinCoreFontsPart2 = {
    "segoe mdl2 assets",
    "segoe print",
    "segoe script",
    "segoe ui",
    "segoe ui emoji",
    "segoe ui historic",
    "segoe ui symbol",
    "sitka",
    "sylfaen",
    "symbol",
    "tahoma",
    "times new roman",
    "trebuchet ms",
    "verdana",
    "webdings",
    "wingdings",
    "sans-serif",
    "serif",
};

constexpr std::array<std::string_view, 4> kGenericCssFamilies = {
    "monospace",
    "system-ui",
    "cursive",
    "fantasy",
};

// Strictly Windows 11+ fonts (MUST be hidden when spoofing Windows 10!)
constexpr std::array<std::string_view, 4> kWindows11OnlyFonts = {
    "segoe ui variable",
    "segoe fluent icons",
    "cascadia mono",
    "cascadia code",
};

constexpr std::array<std::string_view, 7> kFontsZhCn = {
    "microsoft yahei",
    "microsoft yahei ui",
    "simsun",
    "nsimsun",
    "simhei",
    "dengxian",
    "kaiti",
};

constexpr std::array<std::string_view, 4> kFontsZhTw = {
    "microsoft jhenghei",
    "microsoft jhenghei ui",
    "pmingliu",
    "mingliu",
};

constexpr std::array<std::string_view, 8> kFontsJaJp = {
    "yu gothic",
    "yu gothic ui",
    "yu mincho",
    "meiryo",
    "meiryo ui",
    "ms pgothic",
    "ms gothic",
    "biz udgothic",
};

constexpr std::array<std::string_view, 4> kFontsKoKr = {
    "malgun gothic",
    "gulim",
    "dotum",
    "batang",
};

template <size_t N>
bool ContainsFont(const std::array<std::string_view, N>& list, std::string_view lower_name) {
  for (const auto& f : list) {
    if (lower_name == f) return true;
  }
  return false;
}

void FarbleRgbaBufferWithSalt(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one,
    uint32_t domain_salt) {
  if (!rgba || width == 0 || height == 0 || fp_seed == 0) return;

  const size_t total_pixels = width * height;
  if (total_pixels < 4) return;  // Never touch 1x1 / 1x2 color-picker readbacks

  // Snapshot original RGB luminance proxy to detect edges without feedback cascade.
  std::vector<uint8_t> orig(rgba, rgba + total_pixels * 4);

  auto is_edge_or_gradient_pixel = [&](size_t x, size_t y) -> bool {
    const size_t idx = (y * width + x) * 4;
    if (orig[idx + 3] < 32) return false;  // Skip transparent pixels

    auto diff_at = [&](size_t nx, size_t ny) -> int {
      const size_t nidx = (ny * width + nx) * 4;
      return std::abs(static_cast<int>(orig[idx]) - static_cast<int>(orig[nidx])) +
             std::abs(static_cast<int>(orig[idx + 1]) - static_cast<int>(orig[nidx + 1])) +
             std::abs(static_cast<int>(orig[idx + 2]) - static_cast<int>(orig[nidx + 2])) +
             std::abs(static_cast<int>(orig[idx + 3]) - static_cast<int>(orig[nidx + 3]));
    };

    int grad = 0;
    if (x > 0) grad += diff_at(x - 1, y);
    if (x + 1 < width) grad += diff_at(x + 1, y);
    if (y > 0) grad += diff_at(x, y - 1);
    if (y + 1 < height) grad += diff_at(x, y + 1);
    return grad > 0;
  };

  uint64_t base_seed = DeriveOriginSeed(fp_seed, etld_plus_one, domain_salt);
  size_t modified = 0;
  const size_t max_modifications = 96;

  // First pass: perturb transition/glyph-boundary pixels deterministically.
  // Leaves solid-fill regions (grad == 0) 100% untouched!
  for (size_t y = 0; y < height && modified < max_modifications; ++y) {
    for (size_t x = 0; x < width && modified < max_modifications; ++x) {
      if (!is_edge_or_gradient_pixel(x, y)) continue;

      uint64_t px_state = base_seed ^ ((static_cast<uint64_t>(y) << 32) | static_cast<uint64_t>(x));
      const uint64_t r = SplitMix64(px_state);
      // Sparse sampling (~25% of edge pixels) keeps PSNR > 65 dB while guaranteeing distinct hash
      if ((r & 0x3ULL) != 0) continue;

      uint8_t* px = rgba + (y * width + x) * 4;
      const size_t channel = static_cast<size_t>((r >> 4) % 3);
      const int delta = ((r >> 8) & 1ULL) ? 1 : -1;
      int next_val = static_cast<int>(px[channel]) + delta;
      if (next_val < 0) next_val = 1;
      if (next_val > 255) next_val = 254;
      px[channel] = static_cast<uint8_t>(next_val);
      ++modified;
    }
  }
}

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
  if (ContainsFont(kWinCoreFonts, lower) ||
      ContainsFont(kWinCoreFontsPart2, lower) ||
      ContainsFont(kGenericCssFamilies, lower)) {
    return true;
  }
  if (cfg.is_windows_11 && ContainsFont(kWindows11OnlyFonts, lower)) {
    return true;
  }

  const std::string& pack = cfg.regional_font_pack;
  if (pack == "all-cjk" || (cfg.allow_cjk_system_fonts && pack.empty())) {
    return ContainsFont(kFontsZhCn, lower) || ContainsFont(kFontsZhTw, lower) ||
           ContainsFont(kFontsJaJp, lower) || ContainsFont(kFontsKoKr, lower);
  }
  if (pack == "zh-CN") return ContainsFont(kFontsZhCn, lower);
  if (pack == "zh-TW") return ContainsFont(kFontsZhTw, lower);
  if (pack == "ja-JP") return ContainsFont(kFontsJaJp, lower);
  if (pack == "ko-KR") return ContainsFont(kFontsKoKr, lower);
  return false;
}

uint64_t DeriveOriginSeed(uint32_t fp_seed, std::string_view etld_plus_one, uint32_t domain_salt) {
  uint64_t h = 0xcbf29ce484222325ULL ^
               (static_cast<uint64_t>(fp_seed) | (static_cast<uint64_t>(domain_salt) << 32));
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
  FarbleRgbaBufferWithSalt(rgba, width, height, fp_seed, etld_plus_one, 0x43324400u /* "C2D\0" */);
}

std::optional<std::string> QueryWebGlStringParameter(uint32_t pname, const SpaceKernelConfig& cfg) {
  if (!cfg.isolation_enabled) return std::nullopt;
  if (pname == GL_UNMASKED_VENDOR_WEBGL_ENUM && !cfg.webgl_vendor.empty()) {
    return cfg.webgl_vendor;
  }
  if (pname == GL_UNMASKED_RENDERER_WEBGL_ENUM && !cfg.webgl_renderer.empty()) {
    return cfg.webgl_renderer;
  }
  return std::nullopt;
}

std::optional<int32_t> QueryWebGlIntParameter(uint32_t pname, const SpaceKernelConfig& cfg) {
  if (!cfg.isolation_enabled) return std::nullopt;
  const auto& lim = cfg.webgl_limits;
  switch (pname) {
    case GL_MAX_TEXTURE_SIZE_ENUM: return static_cast<int32_t>(lim.max_texture_size);
    case GL_MAX_CUBE_MAP_TEXTURE_SIZE_ENUM: return static_cast<int32_t>(lim.max_cube_map_texture_size);
    case GL_MAX_RENDERBUFFER_SIZE_ENUM: return static_cast<int32_t>(lim.max_renderbuffer_size);
    case GL_MAX_VERTEX_ATTRIBS_ENUM: return static_cast<int32_t>(lim.max_vertex_attribs);
    case GL_MAX_VERTEX_UNIFORM_VECTORS_ENUM: return static_cast<int32_t>(lim.max_vertex_uniform_vectors);
    case GL_MAX_FRAGMENT_UNIFORM_VECTORS_ENUM: return static_cast<int32_t>(lim.max_fragment_uniform_vectors);
    case GL_MAX_VARYING_VECTORS_ENUM: return static_cast<int32_t>(lim.max_varying_vectors);
    case GL_MAX_COMBINED_TEXTURE_IMAGE_UNITS_ENUM: return static_cast<int32_t>(lim.max_combined_texture_image_units);
    case GL_MAX_VERTEX_TEXTURE_IMAGE_UNITS_ENUM: return static_cast<int32_t>(lim.max_vertex_texture_image_units);
    case GL_MAX_SAMPLES_ENUM: return static_cast<int32_t>(lim.max_samples);
    default: return std::nullopt;
  }
}

bool QueryWebGlViewportDims(uint32_t pname, const SpaceKernelConfig& cfg, int32_t out_dims[2]) {
  if (!cfg.isolation_enabled || pname != GL_MAX_VIEWPORT_DIMS_ENUM || !out_dims) {
    return false;
  }
  out_dims[0] = static_cast<int32_t>(cfg.webgl_limits.max_viewport_width);
  out_dims[1] = static_cast<int32_t>(cfg.webgl_limits.max_viewport_height);
  return true;
}

void FarbleWebGlReadPixels(
    uint8_t* rgba,
    size_t width,
    size_t height,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  FarbleRgbaBufferWithSalt(rgba, width, height, fp_seed, etld_plus_one, 0x57474C32u /* "WGL2" */);
}

WebGpuAdapterProfile ResolveWebGpuAdapterProfile(const SpaceKernelConfig& cfg) {
  WebGpuAdapterProfile out;
  if (cfg.isolation_enabled && cfg.webgpu_mode == WebGpuMode::Disabled) {
    out.available = false;
    return out;
  }
  out.available = true;
  out.vendor = cfg.webgpu_vendor.empty() ? "nvidia" : cfg.webgpu_vendor;
  out.architecture = cfg.webgpu_architecture.empty() ? "ada-lovelace" : cfg.webgpu_architecture;
  // Stock Chrome 136 masks `device` and `description` to "" unless chrome://flags developer mode is on.
  out.device = "";
  out.description = "";
  out.max_texture_dimension_2d = cfg.webgl_limits.max_texture_size;
  out.max_buffer_size = (out.vendor == "intel") ? 1073741824ULL : 2147483648ULL;
  return out;
}

void FarbleAudioChannel(
    float* samples,
    size_t count,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  if (!samples || count == 0 || fp_seed == 0) return;

  uint64_t state = DeriveOriginSeed(fp_seed, etld_plus_one, 0x41554430u /* "AUD0" */);
  constexpr size_t kBucket = 64;
  constexpr float kNoiseAmp = 0.0000152587890625f;  // 2^-16
  for (size_t i = 0; i < count; i += kBucket) {
    if (samples[i] == 0.0f) continue;  // Never pollute pure silence
    const uint64_t r = SplitMix64(state);
    const float mag = static_cast<float>((r & 0x7ULL) + 1ULL) * (kNoiseAmp * 0.25f);
    const float sign = (r & 0x8ULL) ? 1.0f : -1.0f;
    samples[i] += sign * mag;
  }
}

PerturbedDomRect PerturbDomRect(
    double x,
    double y,
    double width,
    double height,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  PerturbedDomRect out{x, y, width, height, y, x + width, y + height, x};
  if (fp_seed == 0 || (width == 0.0 && height == 0.0)) {
    return out;
  }

  // Mix input geometry bits so different elements on the same page get distinct coherent subpixel shifts
  uint64_t geom_bits = 0;
  uint64_t tmp = 0;
  std::memcpy(&tmp, &width, sizeof(double));
  geom_bits ^= tmp;
  std::memcpy(&tmp, &height, sizeof(double));
  geom_bits ^= (tmp << 1);

  uint64_t state = DeriveOriginSeed(fp_seed, etld_plus_one, 0x52454354u /* "RECT" */) ^ geom_bits;
  auto micro_delta = [&]() -> double {
    const uint64_t r = SplitMix64(state);
    const int step = static_cast<int>(r % 7ULL) - 3;  // [-3..+3]
    // Power-of-two quantum (2^-13 = 0.0001220703125 px) minimizes IEEE-754 addition rounding
    return static_cast<double>(step) * 0.0001220703125;
  };

  const double nx = (x == 0.0) ? 0.0 : (x + micro_delta());
  const double ny = (y == 0.0) ? 0.0 : (y + micro_delta());
  const double nw = (width <= 0.0) ? width : std::max(0.0, width + micro_delta());
  const double nh = (height <= 0.0) ? height : std::max(0.0, height + micro_delta());

  out.x = nx;
  out.y = ny;
  out.width = nw;
  out.height = nh;
  out.left = nx;
  out.top = ny;
  out.right = nx + nw;
  out.bottom = ny + nh;
  return out;
}

double PerturbTextMetricsWidth(
    double raw_width,
    uint32_t fp_seed,
    std::string_view etld_plus_one) {
  if (fp_seed == 0 || raw_width <= 0.0) return raw_width;
  uint64_t w_bits = 0;
  std::memcpy(&w_bits, &raw_width, sizeof(double));
  uint64_t state = DeriveOriginSeed(fp_seed, etld_plus_one, 0x544D4554u /* "TMET" */) ^ w_bits;
  const uint64_t r = SplitMix64(state);
  const int step = (static_cast<int>(r % 5ULL) - 2);  // [-2..+2], force non-zero if possible
  const int non_zero_step = (step == 0) ? 1 : step;
  return std::max(0.0, raw_width + static_cast<double>(non_zero_step) * 0.0001220703125);
}

ScreenMetrics ResolveScreenMetrics(const SpaceKernelConfig& cfg) {
  ScreenMetrics m = cfg.screen;
  if (m.width == 0) m.width = 1920;
  if (m.height == 0) m.height = 1080;
  if (m.taskbar_height == 0) m.taskbar_height = cfg.is_windows_11 ? 48 : 40;
  m.avail_left = 0;
  m.avail_top = 0;
  m.avail_width = m.width;
  m.avail_height = (m.height > m.taskbar_height) ? (m.height - m.taskbar_height) : m.height;
  m.color_depth = 24;
  m.pixel_depth = 24;
  if (m.device_pixel_ratio <= 0.0) m.device_pixel_ratio = 1.0;
  return m;
}

std::vector<SpeechVoiceSpec> ResolveSpeechVoices(const SpaceKernelConfig& cfg) {
  if (!cfg.speech_voices.empty()) {
    return cfg.speech_voices;
  }
  return {
      {"Microsoft David - English (United States)", "Microsoft David - English (United States)", "en-US", true, true},
      {"Microsoft Mark - English (United States)", "Microsoft Mark - English (United States)", "en-US", true, false},
      {"Microsoft Zira - English (United States)", "Microsoft Zira - English (United States)", "en-US", true, false},
  };
}

std::vector<VirtualMediaDevice> BuildVirtualMediaDevices(
    const SpaceKernelConfig& cfg,
    std::string_view etld_plus_one,
    bool permission_granted) {
  const uint64_t base = DeriveOriginSeed(cfg.fp_seed, etld_plus_one, 0x4D444556u /* "MDEV" */);
  const std::string audio_in_group = MakeDeterministicHex64(base, 1);
  const std::string audio_out_group = MakeDeterministicHex64(base, 2);
  const std::string mic_hw_id = MakeDeterministicHex64(base, 3);
  const std::string spk_hw_id = MakeDeterministicHex64(base, 4);
  const std::string cam_hw_id = MakeDeterministicHex64(base, 5);
  const std::string cam_group = MakeDeterministicHex64(base, 6);

  auto lbl = [&](const char* granted_label) -> std::string {
    return permission_granted ? std::string(granted_label) : std::string();
  };

  std::vector<VirtualMediaDevice> list;
  // Windows Chrome always enumerates "default" + "communications" + physical audioinput
  list.push_back({"audioinput", "default", audio_in_group, lbl("Default - Microphone (Realtek(R) Audio)")});
  list.push_back({"audioinput", "communications", audio_in_group, lbl("Communications - Microphone (Realtek(R) Audio)")});
  list.push_back({"audioinput", mic_hw_id, audio_in_group, lbl("Microphone (Realtek(R) Audio)")});

  if (cfg.has_webcam) {
    list.push_back({"videoinput", cam_hw_id, cam_group, lbl("Integrated Camera")});
  }

  list.push_back({"audiooutput", "default", audio_out_group, lbl("Default - Speakers (Realtek(R) Audio)")});
  list.push_back({"audiooutput", "communications", audio_out_group, lbl("Communications - Speakers (Realtek(R) Audio)")});
  list.push_back({"audiooutput", spk_hw_id, audio_out_group, lbl("Speakers (Realtek(R) Audio)")});
  return list;
}

UaClientHintsHeaders BuildUserAgentClientHints(const SpaceKernelConfig& cfg) {
  const std::string major = cfg.chrome_major.empty() ? "159" : cfg.chrome_major;
  const std::string full = cfg.chrome_full_version.empty() ? "159.0.8154.113" : cfg.chrome_full_version;
  const std::string plat_ver = cfg.platform_version.empty()
                                   ? (cfg.is_windows_11 ? "15.0.0" : "10.0.0")
                                   : cfg.platform_version;

  // Upstream Chromium `GenerateBrandVersionList` dynamic GREASE algorithm
  // (components/embedder_support/user_agent_utils.cc)
  static constexpr std::array<char, 11> kGreasyChars = {
      ' ', '(', ':', '-', '.', '/', ')', ';', '=', '?', '_'};
  static constexpr std::array<const char*, 3> kGreasyVersions = {"8", "99", "24"};
  static constexpr std::array<std::array<size_t, 3>, 6> kOrders = {{
      {0, 1, 2}, {0, 2, 1}, {1, 0, 2}, {1, 2, 0}, {2, 0, 1}, {2, 1, 0}
  }};

  const size_t seed = static_cast<size_t>(std::strtoul(major.c_str(), nullptr, 10));
  const size_t effective_seed = (seed == 0) ? 159u : seed;
  std::string grease_brand = "Not";
  grease_brand.push_back(kGreasyChars[effective_seed % kGreasyChars.size()]);
  grease_brand.push_back('A');
  grease_brand.push_back(kGreasyChars[(effective_seed + 1) % kGreasyChars.size()]);
  grease_brand += "Brand";
  const std::string grease_ver = kGreasyVersions[effective_seed % kGreasyVersions.size()];
  const std::string grease_full = grease_ver + ".0.0.0";

  const std::array<std::string, 3> short_brands = {
      "\"" + grease_brand + "\";v=\"" + grease_ver + "\"",
      "\"Chromium\";v=\"" + major + "\"",
      "\"Google Chrome\";v=\"" + major + "\"",
  };
  const std::array<std::string, 3> full_brands = {
      "\"" + grease_brand + "\";v=\"" + grease_full + "\"",
      "\"Chromium\";v=\"" + full + "\"",
      "\"Google Chrome\";v=\"" + full + "\"",
  };
  const auto& order = kOrders[effective_seed % kOrders.size()];

  UaClientHintsHeaders h;
  h.sec_ch_ua = short_brands[order[0]] + ", " + short_brands[order[1]] + ", " + short_brands[order[2]];
  h.sec_ch_ua_full_version_list =
      full_brands[order[0]] + ", " + full_brands[order[1]] + ", " + full_brands[order[2]];
  h.sec_ch_ua_mobile = "?0";
  h.sec_ch_ua_platform = "\"Windows\"";
  h.sec_ch_ua_platform_version = "\"" + plat_ver + "\"";
  h.sec_ch_ua_arch = "\"x86\"";
  h.sec_ch_ua_bitness = "\"64\"";
  h.sec_ch_ua_model = "\"\"";
  h.sec_ch_ua_wow64 = "?0";
  return h;
}

bool ShouldHideAutomationWebdriver(const SpaceKernelConfig& cfg) {
  return cfg.hide_automation_webdriver;
}

uint64_t ResolveStorageQuotaBytes(const SpaceKernelConfig& cfg, std::string_view etld_plus_one) {
  const uint64_t base_quota = (cfg.storage_quota_bytes > 0)
                                  ? cfg.storage_quota_bytes
                                  : (512ULL * 1024 * 1024 * 1024);
  // Chrome reports ~60% of disk volume as origin storage quota; add deterministic MB-level realism
  uint64_t state = DeriveOriginSeed(cfg.fp_seed, etld_plus_one, 0x51554F54u /* "QUOT" */);
  const uint64_t jitter_mb = (SplitMix64(state) % 2048ULL) * 1024ULL * 1024ULL;
  return (base_quota * 3ULL) / 5ULL + jitter_mb;
}

BatteryState ResolveBatteryState(const SpaceKernelConfig& cfg) {
  BatteryState b;
  if (!cfg.has_battery) {
    // Desktop / Workstation on AC power
    b.charging = true;
    b.charging_time = 0.0;
    b.discharging_time = std::numeric_limits<double>::infinity();
    b.level = 1.0;
    return b;
  }
  // Laptop: deterministic realistic battery level (65%..99%) per Space seed
  uint64_t state = static_cast<uint64_t>(cfg.fp_seed) * 0x9e3779b97f4a7c15ULL;
  const uint64_t r = SplitMix64(state);
  const uint32_t pct = 65u + static_cast<uint32_t>(r % 35ULL);
  b.level = static_cast<double>(pct) / 100.0;
  b.charging = ((r >> 8) & 1ULL) != 0 || pct == 100u;
  if (b.charging) {
    b.charging_time = (pct >= 99u) ? 0.0 : static_cast<double>((100u - pct) * 60u);
    b.discharging_time = std::numeric_limits<double>::infinity();
  } else {
    b.charging_time = std::numeric_limits<double>::infinity();
    b.discharging_time = static_cast<double>(pct * 180u);
  }
  return b;
}

}  // namespace lino::kernel
