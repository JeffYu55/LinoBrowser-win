# Lino Browser for Windows

> Windows 10/11 原生独立仓库：基于魔改 **Chromium / CEF Chrome Runtime**、**Rust 核心引擎 (`lino-core`)**、**`sing-box.exe` 按 Space 隔离代理**、**内核级指纹与字体隔离**、**完整 Chrome 扩展按 Space 隔离** 以及 100% 协议兼容的 **`lino-agent.exe` v2.2 CLI / MCP**。

## 核心能力（Windows 版首期聚焦）

- **多 Space 物理隔离**：每个 Space 绑定独立的 `CefRequestContext` 与 `%LOCALAPPDATA%\Lino\Spaces\<uuid>\` 存储目录，Cookie / LocalStorage / IndexedDB / Cache / 扩展完全隔离；支持临时无痕 Space（Ephemeral）。
- **按 Space 独立 `sing-box` 代理与 Fail-Closed**：支持 Shadowsocks、VMess、VLESS（Reality/uTLS）、Trojan、Hysteria2、TUIC、HTTP/SOCKS5、多跳代理链与绕过规则；固定本地端口热切上游，代理异常自动进入 Fail-Closed（指向无效回环端口）零直连泄露。
- **内核级指纹隔离与反追踪（C++ 补丁层）**：
  - DirectWrite / `FontCache` 内核级用户字体隔离（白名单基线字体 + 按语言放行 CJK，连同 `queryLocalFonts()` 拦截）
  - Canvas / OffscreenCanvas / OfflineAudioContext 按 Space UUID 确定性 Farbling（C++ 层实现，无 JS `Function.prototype.toString` 痕迹，自动豁免 Cloudflare Turnstile / hCaptcha / reCAPTCHA 等人机验证框）
  - `WindowsDevicePreset` 严格一致的 UA + `Sec-CH-UA*` Client Hints + WebGL ANGLE Vendor/Renderer + 硬件核数/内存
  - 原生 ICU/V8 时区与语言覆盖（覆盖 `ServiceWorkerGlobalScope`）
  - 内核级 WebRTC `disable_non_proxied_udp`、禁用 DNS 预取、Link Sanitizer 剥离追踪参数、`Sec-GPC: 1`
- **高性能广告拦截**：Rust 侧集成 `adblock-rust`（直接消费 AdGuard / EasyList 规则）+ 复用原版 `extended-css.min.js` 与 `scriptlets`。
- **按 Space 隔离的完整 Chrome MV3 扩展**：启用 CEF Chrome Runtime，支持解包目录与 `.crx` 安装。
- **内置 AI Agent (`lino-agent.exe` v2.2 CLI + stdio MCP)**：通过仅当前用户可访问的 Windows Named Pipe (`\\.\pipe\lino-agent`) 通信，100% 复用原版 `agent-runtime.js`（注入独立 V8 World），支持并行会话租约与人工接管。

## 双轨构建架构（Dual-Track CI）

- **Track B（`.github/workflows/build-cef-kernel.yml`）**：在大型 Windows 构建机（Self-hosted / Larger Runner）上基于 `patches/chromium/*.patch` 与 `patches/cef/*.patch` 构建并发布预编译魔改 CEF 产物（`lino-cef-win64-*.tar.zst`）。
- **Track A（`.github/workflows/ci-win.yml`）**：标准 GitHub `windows-latest` 日常构建与测试，拉取 Track B 预编译内核，编译 `lino-core`、`lino-agent.exe`、`sing-box.exe`、`ui/` 与 `Lino.exe`，运行单元测试、E2E 回归并打包 NSIS 安装程序。

## 本地快速命令

```bash
# 从 macOS 原仓库同步 WebScripts / AdBlock / i18n / 图标资产
python3 scripts/sync-from-macos.py --src ..

# 运行 Rust 单元测试（需要 Rust toolchain）
cargo test --workspace

# 运行前端单元测试与构建（需要 Node/pnpm）
pnpm --dir ui test && pnpm --dir ui build
```

## 许可证

遵循 [GPL-3.0](LICENSE) 许可证，详见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
