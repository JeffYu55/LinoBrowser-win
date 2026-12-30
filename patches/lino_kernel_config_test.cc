#include "lino_kernel_config.h"
#include "lino_kernel_registry.h"

#include <cassert>
#include <cstring>
#include <iostream>
#include <set>
#include <thread>
#include <vector>

using namespace lino::kernel;

int main() {
  // 0. Rust -> JSON -> C++ SpaceKernelConfig contract roundtrip
  const char* sample_json = R"LINO({
    "spaceId": "11111111-2222-3333-4444-555555555555",
    "isolationEnabled": true,
    "fpSeed": 305419896,
    "fontIsolationEnabled": true,
    "allowCjkSystemFonts": false,
    "preventWebrtcLeak": true,
    "enableGpc": true,
    "timezoneOverride": "America/New_York",
    "acceptLanguage": "en-US,en;q=0.9",
    "webglVendor": "Google Inc. (NVIDIA)",
    "webglRenderer": "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 Direct3D11 vs_5_0 ps_5_0, D3D11)",
    "hardwareConcurrency": 16,
    "deviceMemory": 8
  })LINO";
  KernelConfigRegistry::Instance().SetActiveConfigFromJson(sample_json);
  auto active = KernelConfigRegistry::Instance().GetActiveConfig();
  assert(active->isolation_enabled);
  assert(active->fp_seed == 305419896u);
  assert(active->timezone_override == "America/New_York");
  assert(active->webgl_vendor == "Google Inc. (NVIDIA)");
  assert(active->hardware_concurrency == 16);
  assert(!active->allow_cjk_system_fonts);

  // 1. Challenge exemption checks
  assert(IsChallengeExemptHost("challenges.cloudflare.com"));
  assert(IsChallengeExemptHost("sub.hcaptcha.com"));
  assert(IsChallengeExemptHost("www.google.com", "/recaptcha/api2/anchor"));
  assert(!IsChallengeExemptHost("www.google.com", "/search"));
  assert(!IsChallengeExemptHost("example.com"));

  // 2. DirectWrite font isolation allowlist
  SpaceKernelConfig us_cfg;
  us_cfg.isolation_enabled = true;
  us_cfg.font_isolation_enabled = true;
  us_cfg.allow_cjk_system_fonts = false;
  assert(IsFontAllowed("Segoe UI", us_cfg));
  assert(IsFontAllowed("Consolas", us_cfg));
  assert(!IsFontAllowed("Microsoft YaHei", us_cfg));
  assert(!IsFontAllowed("CustomUserInstalledFont Pro", us_cfg));

  SpaceKernelConfig jp_cfg = us_cfg;
  jp_cfg.allow_cjk_system_fonts = true;
  assert(IsFontAllowed("Yu Gothic", jp_cfg));
  assert(!IsFontAllowed("CustomUserInstalledFont Pro", jp_cfg));

  // 3. Deterministic per-Space Canvas farbling (stable within Space, distinct across Spaces)
  std::vector<uint8_t> canvas_a1(64 * 64 * 4, 128);
  for (size_t i = 3; i < canvas_a1.size(); i += 4) canvas_a1[i] = 255;  // opaque pixels
  std::vector<uint8_t> canvas_a2 = canvas_a1;
  std::vector<uint8_t> canvas_b = canvas_a1;

  FarbleRgbaBuffer(canvas_a1.data(), 64, 64, 0x12345678u, "browserleaks.com");
  FarbleRgbaBuffer(canvas_a2.data(), 64, 64, 0x12345678u, "browserleaks.com");
  FarbleRgbaBuffer(canvas_b.data(), 64, 64, 0x9abcdef0u, "browserleaks.com");

  assert(canvas_a1 == canvas_a2);
  assert(canvas_a1 != canvas_b);

  // Transparent pixels must remain untouched
  std::vector<uint8_t> transparent(16 * 16 * 4, 0);
  std::vector<uint8_t> transparent_orig = transparent;
  FarbleRgbaBuffer(transparent.data(), 16, 16, 0x12345678u, "browserleaks.com");
  assert(transparent == transparent_orig);

  // 4. Deterministic Audio farbling
  std::vector<float> audio_a1(512, 0.5f);
  std::vector<float> audio_a2 = audio_a1;
  std::vector<float> audio_b = audio_a1;
  FarbleAudioChannel(audio_a1.data(), audio_a1.size(), 0x12345678u, "creepjs.test");
  FarbleAudioChannel(audio_a2.data(), audio_a2.size(), 0x12345678u, "creepjs.test");
  FarbleAudioChannel(audio_b.data(), audio_b.size(), 0x9abcdef0u, "creepjs.test");
  assert(audio_a1 == audio_a2);
  assert(audio_a1 != audio_b);

  // 5. 100-Space uniqueness + concurrent registry stress test
  std::set<std::vector<uint8_t>> unique_canvases;
  for (uint32_t s = 1; s <= 100; ++s) {
    std::vector<uint8_t> buf(64 * 64 * 4, 128);
    for (size_t i = 3; i < buf.size(); i += 4) buf[i] = 255;
    FarbleRgbaBuffer(buf.data(), 64, 64, 0x9e3779b1u * s, "creepjs.test");
    unique_canvases.insert(std::move(buf));
  }
  assert(unique_canvases.size() == 100);

  std::vector<std::thread> threads;
  for (int t = 0; t < 4; ++t) {
    threads.emplace_back([t]() {
      for (int i = 0; i < 200; ++i) {
        if (t == 0) {
          SpaceKernelConfig cfg;
          cfg.isolation_enabled = true;
          cfg.fp_seed = static_cast<uint32_t>(i + 1);
          KernelConfigRegistry::Instance().SetActiveConfig(cfg);
        } else {
          auto snap = KernelConfigRegistry::Instance().GetActiveConfig();
          assert(snap != nullptr);
        }
      }
    });
  }
  for (auto& th : threads) th.join();

  std::cout << "All lino_kernel_config C++20 unit & concurrency tests passed!\n";
  return 0;
}
