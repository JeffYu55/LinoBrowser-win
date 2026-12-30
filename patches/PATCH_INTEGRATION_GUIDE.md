# Patched Chromium 136 / CEF 7103 Anti-Detect Kernel Integration Guide (14 Dimensions)

Lino Browser Windows achieves **100% C++ Blink/Content/DirectWrite kernel-level multi-Space fingerprint isolation** with zero JS prototype monkey-patching (`Function.prototype.toString`, `Object.getOwnPropertyDescriptor`, cross-realm `iframe`, and `Error.stack` probes see untouched native V8 C++ builtins).

All algorithms live in the self-contained C++20 kernel module staged into `third_party/blink/renderer/core/lino/` by `scripts/cef/apply_lino_hooks.py`:
- `patches/lino_kernel_config.h` / `patches/lino_kernel_config.cc`
- `patches/lino_kernel_registry.h` / `patches/lino_kernel_registry.cc`

## 14 Kernel Isolation & Spoofing Dimensions

| # | Dimension | Kernel Hook Targets | Anti-Detect Invariant |
| :- | :--- | :--- | :--- |
| 1 | **Process-Per-Space Isolation** | `CefRequestContextImpl::SetLinoSpaceConfig`, `ChromeContentBrowserClientCef::AppendExtraCommandLineSwitches`, `CefContentRendererClient::RenderThreadStarted` | Each Space has its own `BrowserContext` (`UserDataFolder`), its own `--lino-space-id` / `--lino-space-cfg` child processes, and Space-keyed `KernelConfigRegistry` + `ScopedThreadSpaceOverride`. |
| 2 | **OS-Gen & Regional Font Isolation** | `DWriteFontCollectionProxy`, `FontCacheSkiaWin`, `FontAccess::queryLocalFonts` | Hides all user-installed fonts; enforces Windows 10 vs Windows 11 font accuracy (`Segoe UI Variable` hidden on Win10) and regional CJK separation (`zh-CN` vs `zh-TW` vs `ja-JP` vs `ko-KR` vs `western`). |
| 3 | **Edge-Aware Canvas 2D & OffscreenCanvas** | `BaseRenderingContext2D::getImageDataInternal`, `HTMLCanvasElement`, `OffscreenCanvas` | Perturbs only 4-neighbor gradient/glyph transition pixels; leaves uniform solid-fill `getImageData(1x1)` color-picker probes 100% exact (`0` error) while producing distinct per-Space hashes. |
| 4 | **Full WebGL 1/2 Profile & `readPixels`** | `WebGLRenderingContextBase::getParameter`, `ReadPixelsHelper` | Coherent ANGLE D3D11 Vendor/Renderer + PCI hex ID + 12 capability limits (`MAX_TEXTURE_SIZE`, `MAX_VIEWPORT_DIMS`, etc.) + 3D `readPixels` edge-aware farbling. |
| 5 | **Coherent WebGPU (`navigator.gpu`)** | `GPU::requestAdapter`, `GPUAdapterInfo`, `GPUSupportedLimits` | Matches `vendor` (`nvidia`/`intel`/`amd`), `architecture` (`ada-lovelace`/`ampere`/`gen-12lp`/`xe-lpg`/`rdna-3`/`gen-9`), masked empty `device`/`description`, and buffer/texture limits 1:1 with WebGL, or disables `navigator.gpu`. |
| 6 | **Idempotent WebAudio Farbling** | `AudioBuffer::getChannelData`, `RealtimeAnalyser` | Applies deterministic sub-LSB (`2^-16`) noise once per `AudioBuffer` while leaving pure silence (`0.0f`) untouched. |
| 7 | **Invariant-Safe `DOMRect` & `TextMetrics`** | `Element::GetBoundingClientRect`, `Range::getClientRects`, `TextMetrics` | Applies power-of-two (`2^-13` px) deterministic subpixel shifts while preserving `0 == 0`, `right == left + width`, and `bottom == top + height`. |
| 8 | **Screen, Taskbar & CSS `MediaValues`** | `Screen`, `LocalDOMWindow::devicePixelRatio`, `MediaValues` | Synchronizes screen resolution, Win11 (`48px`) vs Win10 (`40px`) taskbar `availHeight`, DPR, and `srgb`/`p3` gamut across JS and CSS `@media`. |
| 9 | **Locale-Matched SAPI Speech Voices** | `SpeechSynthesis::Voices` | Synthesizes exact Windows Microsoft voices matching the Space's locale (never leaking host OS Chinese voices into US/JP/DE Spaces). |
| 10 | **Virtual `mediaDevices` Topology** | `MediaDevices::EnumerateDevices` | Emits Windows Chrome `"default"` + `"communications"` + 64-hex SHA-style device/group IDs matched to Desktop vs Laptop webcam topology. |
| 11 | **High-Entropy UA-CH & `webdriver=false`** | `NavigatorUAData`, `Navigator::webdriver`, Network Request Headers | Synchronizes `Sec-CH-UA-*` headers with `navigator.userAgentData.getHighEntropyValues()` and forces `navigator.webdriver === false` even during `lino-agent` automation. |
| 12 | **Anti-Incognito Storage Quota** | `StorageManager::estimate` | Reports realistic `256/512/1024 GiB` disk quota with deterministic MB jitter so Ephemeral Spaces cannot be fingerprinted via RAM quota size. |
| 13 | **Coherent Battery & NetworkInfo** | `BatteryManager`, `NetworkInformation` | Desktop presets report AC power (`level: 1.0, charging: true`); Laptop presets report deterministic realistic session battery levels. |
| 14 | **Native Worker Timezone & Challenge Exemption** | `TimeZoneController::SetTimeZoneOverride`, `IsChallengeExemptHost` | Covers main frame + `about:blank` iframes + Dedicated/Shared/Service Workers natively, while exempting Cloudflare Turnstile / hCaptcha / reCAPTCHA / Arkose / GeeTest / DataDome frames from noise perturbation. |
