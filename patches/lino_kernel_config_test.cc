#include "lino_kernel_config.h"
#include "lino_kernel_registry.h"

#include <cassert>
#include <cmath>
#include <cstring>
#include <iostream>
#include <set>
#include <thread>
#include <vector>

using namespace lino::kernel;

int main() {
  // 1. Full 14-dimension JSON -> Multi-Tenant Registry + ScopedThreadSpaceOverride isolation
  const char* space_us_json = R"LINO({
    "spaceId": "space-us-win11",
    "isolationEnabled": true,
    "fpSeed": 305419896,
    "isWindows11": true,
    "fontIsolationEnabled": true,
    "allowCjkSystemFonts": false,
    "regionalFontPack": "western",
    "clientRectsFarblingEnabled": true,
    "preventWebrtcLeak": true,
    "hideAutomationWebdriver": true,
    "enableGpc": true,
    "timezoneOverride": "America/New_York",
    "languages": ["en-US", "en"],
    "acceptLanguage": "en-US,en;q=0.9",
    "platformVersion": "15.0.0",
    "chromeMajor": "159",
    "chromeFullVersion": "159.0.8154.113",
    "hardwareConcurrency": 16,
    "deviceMemory": 8,
    "maxTouchPoints": 0,
    "hasBattery": false,
    "hasWebcam": false,
    "storageQuotaBytes": 549755813888,
    "webglVendor": "Google Inc. (NVIDIA)",
    "webglRenderer": "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 (0x00002882) Direct3D11 vs_5_0 ps_5_0, D3D11)",
    "webglLimits": {
      "maxTextureSize": 16384,
      "maxViewportWidth": 32767,
      "maxViewportHeight": 32767,
      "maxSamples": 8
    },
    "webgpuMode": "matchPreset",
    "webgpuVendor": "nvidia",
    "webgpuArchitecture": "ada-lovelace",
    "screen": {
      "width": 2560,
      "height": 1440,
      "taskbarHeight": 48,
      "devicePixelRatio": 1.25,
      "colorDepth": 24,
      "colorGamut": "srgb",
      "hdrSupported": false
    },
    "speechVoices": [
      { "name": "Microsoft David - English (United States)", "voiceUri": "Microsoft David - English (United States)", "lang": "en-US", "localService": true, "isDefault": true }
    ]
  })LINO";

  const char* space_jp_win10_json = R"LINO({
    "spaceId": "space-jp-win10",
    "isolationEnabled": true,
    "fpSeed": 2596069104,
    "isWindows11": false,
    "fontIsolationEnabled": true,
    "allowCjkSystemFonts": true,
    "regionalFontPack": "ja-JP",
    "platformVersion": "10.0.0",
    "hardwareConcurrency": 8,
    "deviceMemory": 8,
    "hasBattery": true,
    "hasWebcam": true,
    "webgpuMode": "disabled",
    "webgpuVendor": "intel",
    "webgpuArchitecture": "gen-9",
    "screen": {
      "width": 1920,
      "height": 1080,
      "taskbarHeight": 40,
      "devicePixelRatio": 1.0,
      "colorDepth": 24,
      "colorGamut": "srgb",
      "hdrSupported": false
    },
    "speechVoices": [
      { "name": "Microsoft Haruka - Japanese (Japan)", "lang": "ja-JP", "localService": true, "isDefault": true }
    ]
  })LINO";

  auto& reg = KernelConfigRegistry::Instance();
  reg.UpsertSpaceConfigFromJson(space_us_json);
  reg.UpsertSpaceConfigFromJson(space_jp_win10_json);
  reg.BindProcessSpaceId("space-us-win11");

  auto us = reg.GetActiveConfig();
  assert(us->space_id == "space-us-win11");
  {
    ScopedThreadSpaceOverride guard("space-jp-win10");
    auto jp = reg.GetActiveConfig();
    assert(jp->space_id == "space-jp-win10");
    assert(!jp->is_windows_11);
  }
  assert(reg.GetActiveConfig()->space_id == "space-us-win11");

  auto jp = reg.GetSpaceConfig("space-jp-win10");

  // 2. OS-Generation (Win10 vs Win11) & Regional CJK Font Isolation
  assert(IsFontAllowed("Segoe UI", *us));
  assert(IsFontAllowed("Segoe UI Variable", *us));   // Win11 has Segoe UI Variable
  assert(!IsFontAllowed("Segoe UI Variable", *jp));  // Win10 MUST hide Segoe UI Variable!
  assert(!IsFontAllowed("Microsoft YaHei", *us));    // Western hides all CJK
  assert(!IsFontAllowed("Yu Gothic", *us));
  assert(IsFontAllowed("Yu Gothic", *jp));           // Japanese pack allows Yu Gothic
  assert(!IsFontAllowed("Microsoft YaHei", *jp));    // Japanese pack MUST hide Simplified Chinese YaHei!
  assert(!IsFontAllowed("CustomUserFont Pro", *jp));

  // 3. Edge-Aware Canvas Farbling: Solid-fill invariance vs Glyph-edge 100-Space uniqueness
  std::vector<uint8_t> solid_canvas(64 * 64 * 4, 200);
  for (size_t i = 3; i < solid_canvas.size(); i += 4) solid_canvas[i] = 255;
  const auto solid_orig = solid_canvas;
  FarbleRgbaBuffer(solid_canvas.data(), 64, 64, us->fp_seed, "browserleaks.com");
  assert(solid_canvas == solid_orig);  // Uniform solid-fill MUST have 0 pixel modifications!

  auto make_glyph_canvas = []() {
    std::vector<uint8_t> buf(64 * 64 * 4, 240);
    for (size_t y = 0; y < 64; ++y) {
      for (size_t x = 0; x < 64; ++x) {
        size_t idx = (y * 64 + x) * 4;
        if ((x >= 12 && x <= 50 && y >= 10 && y <= 24) || (x + y == 60)) {
          buf[idx] = 30;
          buf[idx + 1] = 90;
          buf[idx + 2] = 180;
        }
        buf[idx + 3] = 255;
      }
    }
    return buf;
  };

  auto c_a1 = make_glyph_canvas();
  auto c_a2 = make_glyph_canvas();
  FarbleRgbaBuffer(c_a1.data(), 64, 64, us->fp_seed, "creepjs.test");
  FarbleRgbaBuffer(c_a2.data(), 64, 64, us->fp_seed, "creepjs.test");
  assert(c_a1 == c_a2);  // 100% deterministic within Space

  std::set<std::vector<uint8_t>> unique_canvases;
  for (uint32_t s = 1; s <= 100; ++s) {
    auto buf = make_glyph_canvas();
    FarbleRgbaBuffer(buf.data(), 64, 64, 0x9e3779b1u * s, "creepjs.test");
    unique_canvases.insert(std::move(buf));
  }
  assert(unique_canvases.size() == 100);

  // 4. WebGL Limits + readPixels + WebGPU 1:1 Coherence
  assert(QueryWebGlStringParameter(0x9245, *us).value() == "Google Inc. (NVIDIA)");
  assert(QueryWebGlIntParameter(0x0D33, *us).value() == 16384);
  int32_t vp[2] = {0, 0};
  assert(QueryWebGlViewportDims(0x0D3A, *us, vp) && vp[0] == 32767 && vp[1] == 32767);

  auto wgpu_us = ResolveWebGpuAdapterProfile(*us);
  assert(wgpu_us.available && wgpu_us.vendor == "nvidia" && wgpu_us.architecture == "ada-lovelace");
  assert(wgpu_us.device.empty() && wgpu_us.description.empty());  // Matches Chrome 136 privacy masking
  auto wgpu_jp = ResolveWebGpuAdapterProfile(*jp);
  assert(!wgpu_jp.available);

  // 5. DOMRect & TextMetrics Geometric Lie-Detector Invariants
  auto zero_rect = PerturbDomRect(0.0, 0.0, 0.0, 0.0, us->fp_seed, "creepjs.test");
  assert(zero_rect.width == 0.0 && zero_rect.height == 0.0 && zero_rect.right == 0.0);

  auto r_us = PerturbDomRect(12.5, 40.0, 183.25, 22.0, us->fp_seed, "creepjs.test");
  auto r_jp = PerturbDomRect(12.5, 40.0, 183.25, 22.0, jp->fp_seed, "creepjs.test");
  assert(r_us.right == r_us.left + r_us.width);
  assert(r_us.bottom == r_us.top + r_us.height);
  assert(r_us.width != r_jp.width || r_us.x != r_jp.x);

  const double tm_us = PerturbTextMetricsWidth(94.5, us->fp_seed, "creepjs.test");
  const double tm_jp = PerturbTextMetricsWidth(94.5, jp->fp_seed, "creepjs.test");
  assert(tm_us != 94.5 && tm_us != tm_jp);

  // 6. Screen / Taskbar, SpeechVoices, Virtual MediaDevices, UA-CH, Webdriver, Quota & Battery
  auto scr_us = ResolveScreenMetrics(*us);
  auto scr_jp = ResolveScreenMetrics(*jp);
  assert(scr_us.width == 2560 && scr_us.avail_height == 1440 - 48);
  assert(scr_jp.width == 1920 && scr_jp.avail_height == 1080 - 40);

  auto voices_us = ResolveSpeechVoices(*us);
  auto voices_jp = ResolveSpeechVoices(*jp);
  assert(voices_us[0].lang == "en-US" && voices_jp[0].lang == "ja-JP");

  auto devs_us = BuildVirtualMediaDevices(*us, "meet.example.com", false);
  auto devs_jp = BuildVirtualMediaDevices(*jp, "meet.example.com", false);
  assert(devs_us.size() == 6);  // Desktop without webcam: 3 audioinput + 3 audiooutput
  assert(devs_jp.size() == 7);  // Laptop with webcam: + 1 videoinput
  assert(devs_us[2].device_id.size() == 64 && devs_us[2].device_id != devs_jp[2].device_id);
  assert(devs_us[2].label.empty());  // Label hidden prior to getUserMedia permission

  auto ch_us = BuildUserAgentClientHints(*us);
  auto ch_jp = BuildUserAgentClientHints(*jp);
  assert(ch_us.sec_ch_ua_platform_version == "\"15.0.0\"");
  assert(ch_jp.sec_ch_ua_platform_version == "\"10.0.0\"");
  // Dynamic Chromium GREASE verification for Chrome 159:
  // 159 % 11 = 5 ('/'), 160 % 11 = 6 (')') -> "Not/A)Brand"; 159 % 3 = 0 -> "8"; 159 % 6 = 3 -> {1,2,0}
  assert(ch_us.sec_ch_ua == "\"Chromium\";v=\"159\", \"Google Chrome\";v=\"159\", \"Not/A)Brand\";v=\"8\"");
  assert(ch_us.sec_ch_ua_full_version_list ==
         "\"Chromium\";v=\"159.0.8154.113\", \"Google Chrome\";v=\"159.0.8154.113\", \"Not/A)Brand\";v=\"8.0.0.0\"");
  // Verify milestone bump (160) automatically rotates GREASE brand, version, and permutation order!
  SpaceKernelConfig cfg_160 = *us;
  cfg_160.chrome_major = "160";
  cfg_160.chrome_full_version = "160.0.8190.12";
  auto ch_160 = BuildUserAgentClientHints(cfg_160);
  assert(ch_160.sec_ch_ua != ch_us.sec_ch_ua);
  assert(ch_160.sec_ch_ua.find("160") != std::string::npos);
  assert(ShouldHideAutomationWebdriver(*us));

  const uint64_t quota_us = ResolveStorageQuotaBytes(*us, "browserleaks.com");
  assert(quota_us > 200ULL * 1024 * 1024 * 1024);  // Defeats ephemeral RAM-quota detection

  auto bat_us = ResolveBatteryState(*us);
  auto bat_jp = ResolveBatteryState(*jp);
  assert(bat_us.charging && bat_us.level == 1.0);
  assert(bat_jp.level >= 0.65 && bat_jp.level <= 0.99);

  // 7. Multi-threaded Space-scoped concurrent stress test
  std::vector<std::thread> threads;
  for (int t = 0; t < 6; ++t) {
    threads.emplace_back([t, &reg]() {
      for (int i = 0; i < 300; ++i) {
        if (t % 2 == 0) {
          ScopedThreadSpaceOverride g("space-us-win11");
          assert(reg.GetActiveConfig()->is_windows_11);
        } else {
          ScopedThreadSpaceOverride g("space-jp-win10");
          assert(!reg.GetActiveConfig()->is_windows_11);
        }
      }
    });
  }
  for (auto& th : threads) th.join();

  std::cout << "All 14-dimension anti-detect C++20 unit, lie-detector & concurrency tests PASSED!\n";
  return 0;
}
