# Patched Chromium / CEF Integration Guide (Track B)

All per-Space fingerprint, font isolation, and privacy algorithms live in the self-contained C++20 module:
- `patches/lino_kernel_config.h`
- `patches/lino_kernel_config.cc`

During Track B (`scripts/cef/build_patched_cef.ps1`), those two files are copied into `chromium/src/third_party/blink/renderer/core/lino/` and wired at 6 minimal upstream hook points so rebasing across Chromium milestones remains low-friction:

1. **CEF API Surface (`cef/include/cef_request_context.h`, `cef/libcef/browser/request_context_impl.cc`)**
   - Add `CefRequestContext::SetLinoSpaceConfig(const CefString& json_config)` storing parsed `SpaceKernelConfig` on `BrowserContext` user-data and propagating via renderer Mojo/IPC on `RenderProcessCreated`.
2. **DirectWrite Kernel Font Isolation (`content/child/dwrite_font_proxy/dwrite_font_collection_proxy.cc`, `third_party/blink/renderer/platform/fonts/win/font_cache_skia_win.cc`, `LocalFontAccessManager`)**
   - Filter enumerated font families through `lino::kernel::IsFontAllowed(family, cfg)` so user-installed fonts are invisible to CSS metrics, Canvas `measureText`, and `window.queryLocalFonts()`.
3. **Canvas / OffscreenCanvas Deterministic Farbling (`third_party/blink/renderer/modules/canvas/canvas2d/base_rendering_context_2d.cc`, `html_canvas_element.cc`)**
   - On pixel readback (`getImageData`, `toDataURL`, `convertToBlob`), skip if `IsChallengeExemptHost(host, path)`; otherwise invoke `lino::kernel::FarbleRgbaBuffer(...)`.
4. **OfflineAudioContext Farbling (`third_party/blink/renderer/modules/webaudio/audio_buffer.cc`)**
   - Skip if `IsChallengeExemptHost(...)`; otherwise invoke `lino::kernel::FarbleAudioChannel(...)`.
5. **WebGL / Hardware / Client Hints Consistency (`webgl_rendering_context_base.cc`, `navigator_concurrent_hardware.cc`, `navigator_device_memory.cc`, `navigator_ua_data.cc`)**
   - Return Space `WindowsDevicePreset` values natively across Window + Dedicated/Shared/Service Workers.
6. **Native Timezone & Locale (`third_party/blink/renderer/core/timezone/timezone_controller.cc`)**
   - Apply `TimeZoneController::SetTimeZoneOverride(cfg.timezone_override)` on Space context init so `ServiceWorkerGlobalScope` inherits the Space timezone natively.
