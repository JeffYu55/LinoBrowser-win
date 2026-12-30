<div align="center">
  <img width="120" height="120" src="resources/assets/icon.png" alt="Lino Browser for Windows">
  <h1>Lino Browser for Windows</h1>
  <p><strong>专为 Windows 10/11 打造的原生隔离浏览器 — 多 Space 物理隔离、按空间独立代理、完整 Chrome MV3 扩展、14 维内核反检测架构与内置 AI Agent (CLI &amp; MCP)。</strong></p>

  <p>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/releases/latest">下载最新版 (Releases)</a>
    ·
    <a href="#快速开始与下载安装">安装指南</a>
    ·
    <a href="#ai-agent-全功能结构化-cli--mcp-v30">AI Agent (CLI &amp; MCP)</a>
    ·
    <a href="#系统架构">系统架构</a>
    ·
    <a href="README.en.md">English</a>
  </p>

  <p>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/releases/latest"><img src="https://img.shields.io/github/v/release/JeffYu55/LinoBrowser-win?style=flat-square&label=Release&color=2ea44f" alt="Latest Release"></a>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/actions/workflows/ci-win.yml"><img src="https://img.shields.io/github/actions/workflow/status/JeffYu55/LinoBrowser-win/ci-win.yml?branch=main&style=flat-square&label=Windows%20CI" alt="Windows CI"></a>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/releases"><img src="https://img.shields.io/github/downloads/JeffYu55/LinoBrowser-win/total?style=flat-square&label=Downloads&color=0969da" alt="Total Downloads"></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=flat-square&logo=windows" alt="Windows 10/11 x64">
    <img src="https://img.shields.io/badge/Engine-C%2B%2B20%20%2B%20CEF%20%2B%20Rust-f74c00?style=flat-square" alt="C++20 + CEF + Rust">
    <a href="LICENSE"><img src="https://img.shields.io/github/license/JeffYu55/LinoBrowser-win?style=flat-square&color=2ea44f" alt="GPL-3.0"></a>
  </p>
</div>

---

> **项目来源声明**：本项目基于开源项目 [**the-lino/LinoBrowser**](https://github.com/the-lino/LinoBrowser)（macOS 原生版，GPL-3.0，源自 [Ora Browser](https://github.com/the-ora/browser)）移植与改进而来，面向 Windows 10/11（x64）独立重构底层引擎并扩展了 14 维反检测隔离架构、Space 零重启热更新以及全功能 AI CLI / MCP v3.0。感谢原项目作者与开源社区的杰出贡献。

**Lino Browser for Windows** 底层采用 **C++20 CEF（Chrome-Style Runtime）+ Rust 核心引擎（`lino-core` / `lino-cable`）+ 嵌入式 `sing-box.exe` + React 19 UI**，将多环境物理隔离、按空间代理分流、广告拦截、DPAPI 密码与 Passkey、全功能结构化 AI CLI / MCP 统一到一个轻快可控的桌面浏览器中。

---

## 快速开始与下载安装

前往 [**GitHub Releases**](https://github.com/JeffYu55/LinoBrowser-win/releases/latest) 选择以下任一版本直接免登录下载：

| 发行包 | 体积（约） | 适用场景 |
| :--- | :---: | :--- |
| **`Lino-Browser-1.7.7-win64-setup.exe`** | ~155 MB | **推荐**：标准 NSIS 图形安装程序（中/英文界面、自动创建快捷方式、注册默认浏览器并安装 `lino-agent.exe`） |
| **`Lino-Browser-1.7.7-win64-portable.zip`** | ~215 MB | **免安装便携版**：解压到任意目录后直接双击 `Lino.exe` 运行 |
| **`SHA256SUMS.txt`** | < 1 KB | 安装包与便携版 SHA-256 完整性校验文件 |

> **首次启动提示（Windows SmartScreen）**：开源社区版暂未购置商业 EV 代码签名证书，首次运行若弹出 SmartScreen 提示，点击「更多信息 → 仍要运行」即可。

---

## 核心特性

### 1. 多 Space 物理隔离与零重启热更新
- **完全独立存储**：每个 Space 绑定独立的 `CefRequestContext` 与 `%LOCALAPPDATA%\Lino\Spaces\<uuid>\` 磁盘目录，Cookie、LocalStorage、IndexedDB、Cache 与扩展彼此物理隔绝；支持阅后即焚的无痕空间（Ephemeral Space）。
- **零重启热创建 / 热更新 / 热删除**：通过 Rust `SpaceEventBus` + C++20 `SpaceContextManager` + React UI 实时联动，新建、修改环境或删除 Space 时无需重启浏览器即可动态生效；删除 Space 时自动强关该空间全部标签页、停止对应 `sing-box`、撤销 Agent 租约并重试彻底清理磁盘目录。
- **三态标签页冻结**：支持 Active / Frozen / Discarded 三态内存回收与分屏浏览，且自动保护 AI Agent 租用中的标签页不被误冻结。

### 2. 按 Space 独立 `sing-box` 代理与 Fail-Closed 防泄露
- 内置精简版 **`sing-box.exe`（`with_quic`, `with_utls`, `with_clash_api`）**，原生支持 **VLESS (Reality/uTLS)、VMess、Trojan、Shadowsocks、Hysteria2、TUIC、HTTP/SOCKS5**、多跳代理链（`detour`）与订阅批量解析。
- 固定本地端口热切换上游节点；代理进程异常时自动切换至 **Fail-Closed（`127.0.0.1:1`）**，杜绝直连泄露真实 IP。
- 强制开启 WebRTC `disable_non_proxied_udp` 与禁用 DNS 预取。

### 3. 14 维反检测隔离架构（零 JS Hook 设计）
- 内置 **8 套真实采集的 Windows 10/11 物理硬件画像**（含一致的 UA、动态 GREASE `Sec-CH-UA*`、WebGL ANGLE 参数与限值表、WebGPU 架构映射、屏幕与任务栏 `availHeight`、Win10/Win11 代际与分语种 CJK 字体列表、Locale 专属 SAPI 语音及虚拟 `mediaDevices` 拓扑）。
- **双轨内核支持**：
  - **Track A（标准发行版）**：使用官方稳定版预编译 CEF（当前 `158.0.7` / Chromium `158.0.8127.108`），开箱即用，具备独立 `CefRequestContext`、每空间代理、请求头对齐（`Sec-GPC: 1`、`Accept-Language`、`Sec-CH-UA*`）、WebRTC 防泄露与完整 `lino-core` 引擎。
  - **Track B（魔改内核增强版）**：仓库内置完整 C++20 14 维底层反检测补丁库（`patches/lino_kernel_{config,registry}.{h,cc}` + 10 处 Chromium/CEF 函数体 Hook 注入器 `scripts/cef/apply_lino_hooks.py`），在接入大规格 Windows 构建机发布魔改 CEF 归档后，CI 会自动切换为 `-DLINO_PATCHED_CEF=ON` 启用 DirectWrite 字体拦截、纯色零误差 Canvas/WebGL/Audio 确定性加噪与 `DOMRect` 亚像素微扰。

### 4. 广告拦截、扩展、密码与原生体验
- **高性能广告拦截**：Rust 侧集成最新 **`adblock-rust 0.14`**（多线程 `Send + Sync`），内置 9 份 AdGuard / EasyList 规则基线、Link Sanitizer 追踪参数剥离（`fbclid` / `gclid` / `utm_*` 等）与 `extended-css.min.js`。
- **完整 Chrome MV3 扩展 & 用户脚本**：按 Space 隔离目录加载扩展；内置 Greasemonkey / Tampermonkey `.user.js` 解析与 `GM_*` 运行时注入。
- **Windows DPAPI 密码库 & BLE 混合 Passkey**：基于 Windows `CryptProtectData` 用户级加密的 SQLite 密码库、兼容 Chrome/Edge/Bitwarden/1Password 的 RFC 4180 CSV 导入导出、`duckduckgo-autofill.js` 自动填充，以及基于 `btleplug` WinRT BLE 的跨设备二维码 Passkey（`lino-cable`）。
- **一键迁移 & 中文拼音 Omnibox**：支持从 Chrome / Edge / Brave / Firefox / Netscape HTML 导入书签与历史（自动快照拷贝绕过 SQLite 锁）；`Ctrl+L` 统一启动器支持中文拼音首字母检索与 11 款内置搜索引擎别名（`@g` `@b` `@k` `@p` `@c` `@gpt` `@gem` 等）。

---

## AI Agent 全功能结构化 CLI & MCP (`lino-agent.exe` v3.0)

Lino Browser 将**全部 19 项浏览器能力 CLI 化为 21 个结构化域**，专为 Claude、Codex、Cursor、Antigravity 等 AI Agent 设计，提供低 Token 语义树快照、并行会话标签租约、人工接管（Human Handoff）与离线 `--local` 直调模式（100% 向下兼容 v2.2 协议）：

```powershell
# 1. 查看全部 21 个功能域与机器可读 JSON Schema（支持离线自发现）
lino-agent.exe schema

# 2. 统一结构化单参数直调（支持 --local 直接操作本地 SQLite/Rust 引擎，也支持 --stdin）
lino-agent.exe call app.version --local
lino-agent.exe call env.presets --local
'{"op":"space.create","params":{"name":"AI-Research","ephemeral":true}}' | lino-agent.exe call --stdin --local
'{"op":"proxy.build-config","params":{"payload":"vless://..."}}' | lino-agent.exe call --stdin --local
'{"op":"adblock.sanitize-url","params":{"url":"https://example.com/?fbclid=123&ok=1"}}' | lino-agent.exe call --stdin --local

# 3. 作为标准 stdio JSON-RPC MCP Server 启动（自动导出 21 个带完整 inputSchema 的 MCP Tool）
lino-agent.exe mcp

# 4. 自动为本机 Claude / Codex / Cursor / Antigravity 写入 Skill 配置
lino-agent.exe setup
```

- 进程间通信采用仅限当前 Windows 用户访问的命名管道：`\\.\pipe\lino-agent`
- Agent 文件读写严格白名单限制在 `%TEMP%` 与 `%USERPROFILE%\Downloads`
- 完整 CLI Schema 见 [`resources/schemas/lino-cli-schema.json`](resources/schemas/lino-cli-schema.json)

---

## 系统架构

```mermaid
flowchart LR
    UI["React 19 + Tailwind v4 UI\n(lino://ui)"] <--> Host["C++20 CEF Chrome-Style Host\n(Lino.exe · Win32 / DWM)"]
    AI["AI Agents / Claude / Cursor\n(lino-agent.exe v3.0 · MCP)"] <-->|Named Pipe NDJSON| Core
    Host <-->|16 C-ABI FFI Symbols| Core["Rust Core Engine\n(lino_core.lib + lino_cable.lib)"]
    Core --> DB["SQLite WAL\nSpaces / Tabs / History / DPAPI Vault"]
    Core --> AdBlock["adblock-rust 0.14\n+ Link Sanitizer"]
    Core --> Proxy["Per-Space sing-box.exe\n(Fail-Closed Sidecar)"]
    Core --> BLE["WinRT BLE Passkey\n(btleplug caBLE)"]
    Host --> CEF["Per-Space CefRequestContext\n(Chrome MV3 + Isolated Storage)"]
```

---

## 从源码构建（Windows 10/11 x64）

依赖：Visual Studio 2022/2026（C++20 与 CMake）、Rust stable (`x86_64-pc-windows-msvc`)、Node.js 24 + pnpm 10、Go 1.26、Python 3.10+、NSIS。

```powershell
# 1. 运行 Rust 单元测试并编译静态库与 lino-agent.exe
cargo test --workspace
cargo build --workspace --release

# 2. 构建前端 UI 壳层
pnpm --dir ui install
pnpm --dir ui test
pnpm --dir ui build

# 3. 构建精简版 Windows x64 sing-box.exe（Git Bash）
bash ./scripts/build-sing-box.sh

# 4. 下载官方最新稳定版 CEF Windows64 到 third_party/cef 后编译 Lino.exe
cmake -B build -A x64 -DCEF_ROOT="$PWD/third_party/cef" -DLINO_CORE_LIB_DIR="$PWD/target/release"
cmake --build build --config Release --target Lino -- /m

# 5. 打包 NSIS 安装程序
Copy-Item target/release/lino-agent.exe build/Release/lino-agent.exe
New-Item -ItemType Directory -Force -Path dist | Out-Null
makensis packaging/windows/lino-installer.nsi
```

### 自动追随上游最新稳定 Chromium / CEF 版本

```bash
python3 scripts/cef/resolve_latest_cef.py --channel stable --platform windows64 --write
```

---

## 开源许可与致谢

本项目遵循 [**GPL-3.0**](LICENSE) 开源许可证，**基于原项目 [the-lino/LinoBrowser](https://github.com/the-lino/LinoBrowser)（GPL-3.0，源自 [Ora Browser](https://github.com/the-ora/browser)）移植并改进而来**。所有复用资产（`agent-runtime.js`、`mark.js`、`duckduckgo-autofill.js`、AdBlock 规则基线、多语言文案与图标）均保留原项目归属与许可；第三方组件许可声明详见 [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md)。
