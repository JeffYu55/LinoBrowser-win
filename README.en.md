<div align="center">
  <img width="120" height="120" src="resources/assets/icon.png" alt="Lino Browser for Windows">
  <h1>Lino Browser for Windows</h1>
  <p><strong>A native Windows 10/11 isolated browser — per-Space storage &amp; sing-box proxy routing, Chrome MV3 extensions, 14-dimension kernel anti-detect architecture, and a full-coverage AI Agent CLI &amp; MCP server.</strong></p>

  <p>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/releases/latest">Download Latest Release</a>
    ·
    <a href="README.md">简体中文</a>
  </p>

  <p>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/releases/latest"><img src="https://img.shields.io/github/v/release/JeffYu55/LinoBrowser-win?style=flat-square&label=Release&color=2ea44f" alt="Latest Release"></a>
    <a href="https://github.com/JeffYu55/LinoBrowser-win/actions/workflows/ci-win.yml"><img src="https://img.shields.io/github/actions/workflow/status/JeffYu55/LinoBrowser-win/ci-win.yml?branch=main&style=flat-square&label=Windows%20CI" alt="Windows CI"></a>
    <img src="https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-0078d4?style=flat-square&logo=windows" alt="Windows 10/11 x64">
    <a href="LICENSE"><img src="https://img.shields.io/github/license/JeffYu55/LinoBrowser-win?style=flat-square&color=2ea44f" alt="GPL-3.0"></a>
  </p>
</div>

> **Upstream Attribution**: This project is a Windows 10/11 (x64) native port and enhancement built upon the original [**the-lino/LinoBrowser**](https://github.com/the-lino/LinoBrowser) (macOS, GPL-3.0, derived from [Ora Browser](https://github.com/the-ora/browser)), introducing a C++20 CEF + Rust engine, 14-dimension anti-detect architecture, zero-restart Space hot reload, and the `lino-agent` v3.0 structured CLI/MCP plane.

## Download & Installation

Grab the latest Windows x64 binaries from [GitHub Releases](https://github.com/JeffYu55/LinoBrowser-win/releases/latest):

- **`Lino-Browser-1.7.7-win64-setup.exe`** — Standard NSIS installer (English & Simplified Chinese UI, shortcuts, default browser registration, and `lino-agent.exe`).
- **`Lino-Browser-1.7.7-win64-portable.zip`** — Zero-install portable bundle; extract and launch `Lino.exe`.

## Highlights

- **Physically Isolated Spaces with Zero-Restart Hot Reload** — Dedicated `CefRequestContext` & profile directory per Space, ephemeral incognito Spaces, and live hot-create / hot-update / hot-delete without restarting.
- **Per-Space `sing-box` Proxy & Fail-Closed Guard** — VLESS (Reality/uTLS), VMess, Trojan, Shadowsocks, Hysteria2, TUIC, HTTP/SOCKS5, multi-hop chains, and automatic Fail-Closed (`127.0.0.1:1`) on sidecar drop.
- **14-Dimension Anti-Detect Architecture** — 8 coherent Windows 10/11 hardware presets, dynamic GREASE `Sec-CH-UA*`, WebRTC `disable_non_proxied_udp`, plus optional Track B patched CEF C++ kernel hooks (`patches/`).
- **Native Rust Core (`lino-core` + `lino-cable`)** — `adblock-rust 0.14`, Link Tracking Sanitizer, Windows DPAPI encrypted password vault, WinRT BLE hybrid QR passkeys, and Chrome/Edge/Brave/Firefox importer.
- **Structured AI Control Plane (`lino-agent.exe` v3.0)** — All 19 browser features exposed across 21 structured domains via `lino-agent schema`, `lino-agent call <domain.action>`, and 21 stdio MCP tools (`lino-agent mcp`).

## AI Agent Quick Start

```powershell
lino-agent.exe schema
lino-agent.exe call env.presets --local
lino-agent.exe mcp
```

## License

Licensed under [GPL-3.0](LICENSE). Ported and improved from [the-lino/LinoBrowser](https://github.com/the-lino/LinoBrowser) (originally forked from [Ora Browser](https://github.com/the-ora/browser)). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
