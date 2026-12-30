use serde_json::{json, Value};

use crate::agent::{AGENT_CLI_VERSION, AGENT_PIPE_NAME, AGENT_PROTOCOL_VERSION};
use crate::env::{DEFAULT_WIN_CHROME_FULL, DEFAULT_WIN_CHROME_MAJOR};

/// Canonical machine-readable JSON Schema catalog for ALL 19 Lino Browser features
/// exposed as 21 structured CLI & MCP tool domains.
///
/// Consumed by:
/// - `lino-agent schema [--domain <name>]`
/// - `lino-agent mcp` (`tools/list` with full JSON Schema `inputSchema`)
/// - `lino-agent call <domain.action> '<json>'`
pub fn build_cli_schema_catalog() -> Value {
    json!({
        "schemaVersion": "3.0.0",
        "cliVersion": AGENT_CLI_VERSION,
        "protocolVersion": AGENT_PROTOCOL_VERSION,
        "chromiumMajor": DEFAULT_WIN_CHROME_MAJOR,
        "chromiumVersion": DEFAULT_WIN_CHROME_FULL,
        "ipcEndpoint": AGENT_PIPE_NAME,
        "invocationModes": {
            "subcommand": "lino-agent <domain> <action> [--flags]",
            "structuredJson": "lino-agent call <domain.action> '<json_params>'",
            "stdinJson": "echo '{\"op\":\"env.presets\"}' | lino-agent call --stdin",
            "mcpStdio": "lino-agent mcp"
        },
        "responseEnvelope": {
            "success": { "ok": true, "op": "string", "data": "object" },
            "error": { "ok": false, "code": "AgentErrorCode", "message": "string" }
        },
        "tools": build_mcp_tool_definitions()
    })
}

/// Returns MCP-compatible tool definitions (`name`, `domain`, `feature`, `description`, `offlineCapable`, `inputSchema`)
/// covering every single one of Lino Browser's 19 features.
pub fn build_mcp_tool_definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "lino_schema",
            "op": "schema.get",
            "domain": "schema",
            "feature": "AI Discovery",
            "offlineCapable": true,
            "description": "Return machine-readable JSON Schema catalog of all Lino CLI & MCP operations.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "domain": { "type": "string", "description": "Optional domain filter (e.g. env, proxy, tab, password)" }
                }
            }
        }),
        json!({
            "name": "lino_session",
            "op": "session",
            "domain": "session",
            "feature": "AI Agent Sessions",
            "offlineCapable": false,
            "description": "Create, inspect, list, or close parallel-safe agent sessions and tab leases.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["new", "info", "list", "close"] }
                }
            }
        }),
        json!({
            "name": "lino_space",
            "op": "space",
            "domain": "space",
            "feature": "Spaces & Isolation",
            "offlineCapable": true,
            "description": "List, inspect, create (persistent or --ephemeral), update, bind, delete, or close isolated browser Spaces.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "get", "create", "update", "bind", "delete", "close"] },
                    "spaceId": { "type": "string" },
                    "name": { "type": "string" },
                    "emoji": { "type": "string" },
                    "ephemeral": { "type": "boolean" },
                    "devicePresetId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_env",
            "op": "env",
            "domain": "env",
            "feature": "14-Dimension Kernel Anti-Detect Environment",
            "offlineCapable": true,
            "description": "Inspect presets, configure all 14 kernel fingerprint dimensions (DirectWrite fonts, Canvas/WebGL/WebGPU/Audio/DOMRect farbling, Screen, SAPI voices, MediaDevices, WebRTC, TZ/Locale), rotate fingerprint seed, or export raw SpaceKernelConfig JSON.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["presets", "get", "set", "rotate-seed", "kernel-config"] },
                    "spaceId": { "type": "string" },
                    "isIsolationEnabled": { "type": "boolean" },
                    "devicePresetId": { "type": "string" },
                    "webgpuMode": { "type": "string", "enum": ["matchPreset", "disabled"] },
                    "fontIsolationEnabled": { "type": "boolean" },
                    "clientRectsFarblingEnabled": { "type": "boolean" },
                    "screenIsolationEnabled": { "type": "boolean" },
                    "mediaDevicesSpoofEnabled": { "type": "boolean" },
                    "speechVoicesIsolationEnabled": { "type": "boolean" },
                    "preventWebrtcLeak": { "type": "boolean" },
                    "timezone": { "type": "string" },
                    "languages": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "lino_proxy",
            "op": "proxy",
            "domain": "proxy",
            "feature": "Per-Space sing-box Proxy & Chains",
            "offlineCapable": true,
            "description": "Parse proxy URIs/Base64 subscriptions (VLESS/VMess/Trojan/SS/Hy2/TUIC/HTTP/SOCKS5), build sing-box configs, bind per-Space proxies or chains, inspect Fail-Closed status, test Clash API latency, or resolve GeoIP.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["parse", "list", "add", "remove", "chain-create", "bind", "status", "build-config", "test", "geoip"] },
                    "payload": { "type": "string" },
                    "spaceId": { "type": "string" },
                    "bindingKind": { "type": "string", "enum": ["system", "direct", "node", "customNode", "savedProxy"] },
                    "nodeId": { "type": "string" },
                    "chainName": { "type": "string" },
                    "chainNodeIds": { "type": "array", "items": { "type": "string" } },
                    "bypassLocalNetworks": { "type": "boolean" },
                    "bypassRules": { "type": "array", "items": { "type": "string" } }
                }
            }
        }),
        json!({
            "name": "lino_tab",
            "op": "tab",
            "domain": "tab",
            "feature": "Tabs, Pinned Folders, Split View & 3-State Freeze",
            "offlineCapable": true,
            "description": "List, open, activate, close, pin, fav, freeze, unfreeze, discard, split/unsplit tabs, and manage pinned folders.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "open", "activate", "close", "reopen", "pin", "fav", "freeze", "unfreeze", "discard", "split", "unsplit", "folder-create", "folder-toggle"] },
                    "spaceId": { "type": "string" },
                    "tabId": { "type": "string" },
                    "url": { "type": "string" },
                    "title": { "type": "string" },
                    "folderName": { "type": "string" },
                    "folderId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_page",
            "op": "page",
            "domain": "page",
            "feature": "Page Automation & Semantic Observation",
            "offlineCapable": false,
            "description": "Navigate, capture semantic DOM snapshot with @eN refs, run batched actions (click/fill/type/drag/upload/frame/dialog), wait, screenshot, eval JS, inspect logs, or handoff to human.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["open", "goto", "snapshot", "batch", "click", "fill", "type", "drag", "rightclick", "click-xy", "press", "upload", "wait", "get", "find", "screenshot", "viewport", "eval", "frames", "frame", "dialog", "logs", "handoff"] },
                    "url": { "type": "string" },
                    "ref": { "type": "string" },
                    "text": { "type": "string" },
                    "steps": { "type": "array", "items": { "type": "object" } },
                    "filePath": { "type": "string" },
                    "out": { "type": "string" },
                    "js": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_zoom",
            "op": "zoom",
            "domain": "zoom",
            "feature": "Per-Host Page Zoom",
            "offlineCapable": true,
            "description": "Get, set (0.25..5.0), zoom in, zoom out, or reset per-host page zoom level with CEF logarithmic conversion.",
            "inputSchema": {
                "type": "object",
                "required": ["action", "host"],
                "properties": {
                    "action": { "type": "string", "enum": ["get", "set", "in", "out", "reset"] },
                    "host": { "type": "string" },
                    "factor": { "type": "number", "minimum": 0.25, "maximum": 5.0 }
                }
            }
        }),
        json!({
            "name": "lino_find_in_page",
            "op": "find-in-page",
            "domain": "find-in-page",
            "feature": "Find in Page (mark.js)",
            "offlineCapable": false,
            "description": "Search, navigate next/previous match, or clear highlights in the active tab.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["search", "next", "prev", "clear"] },
                    "query": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_adblock",
            "op": "adblock",
            "domain": "adblock",
            "feature": "AdBlock (adblock-rust) & Link Sanitizer",
            "offlineCapable": true,
            "description": "Inspect/configure per-Space adblock buckets (ads/privacy/regional/annoyances), manage domain allowlist, test URL blocking, or strip tracking query params.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["status", "set", "allow-domain", "disallow-domain", "check", "sanitize-url"] },
                    "spaceId": { "type": "string" },
                    "enabled": { "type": "boolean" },
                    "blockRegional": { "type": "boolean" },
                    "blockAnnoyances": { "type": "boolean" },
                    "domain": { "type": "string" },
                    "url": { "type": "string" },
                    "sourceUrl": { "type": "string" },
                    "resourceType": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_privacy",
            "op": "privacy",
            "domain": "privacy",
            "feature": "Privacy, Cookies & Site Data",
            "offlineCapable": true,
            "description": "Inspect/update per-Space cookies policy, tracker blocking, GPC header, or clear Space/host site data.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["get", "set", "clear-data"] },
                    "spaceId": { "type": "string" },
                    "cookiesPolicy": { "type": "string", "enum": ["allowAll", "blockThirdParty", "blockAll"] },
                    "blockThirdPartyTrackers": { "type": "boolean" },
                    "blockFingerprinting": { "type": "boolean" },
                    "host": { "type": "string" },
                    "types": { "type": "array", "items": { "type": "string", "enum": ["cookies", "cache", "all"] } }
                }
            }
        }),
        json!({
            "name": "lino_extension",
            "op": "extension",
            "domain": "extension",
            "feature": "Per-Space Chrome MV3 Extensions",
            "offlineCapable": true,
            "description": "List, install (unpacked dir or CRX), enable, disable, or remove Chrome MV3 extensions strictly scoped to a Space.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "install", "enable", "disable", "remove"] },
                    "spaceId": { "type": "string" },
                    "path": { "type": "string" },
                    "extensionId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_userscript",
            "op": "userscript",
            "domain": "userscript",
            "feature": "Userscripts (.user.js)",
            "offlineCapable": true,
            "description": "Parse // ==UserScript== headers, install/list/toggle/remove scripts, and test URL @match/@exclude patterns.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "parse", "install", "enable", "disable", "remove", "match-check"] },
                    "spaceId": { "type": "string" },
                    "scriptId": { "type": "string" },
                    "source": { "type": "string" },
                    "filePath": { "type": "string" },
                    "url": { "type": "string" },
                    "isMainFrame": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "lino_password",
            "op": "password",
            "domain": "password",
            "feature": "Windows DPAPI Password Vault & Autofill",
            "offlineCapable": true,
            "description": "List/search DPAPI-encrypted saved credentials (passwords redacted unless reveal=true), save/delete entries, or import/export Chrome/Edge/Bitwarden/1Password CSV.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "save", "delete", "import-csv", "export-csv", "autofill-match"] },
                    "spaceId": { "type": "string" },
                    "host": { "type": "string" },
                    "origin": { "type": "string" },
                    "username": { "type": "string" },
                    "password": { "type": "string" },
                    "csvText": { "type": "string" },
                    "filePath": { "type": "string" },
                    "reveal": { "type": "boolean" }
                }
            }
        }),
        json!({
            "name": "lino_passkey",
            "op": "passkey",
            "domain": "passkey",
            "feature": "Hybrid Passkeys (lino-cable WinRT BLE)",
            "offlineCapable": false,
            "description": "Query caBLE v2 hybrid BLE passkey transport status, start QR ceremony, or cancel active ceremony.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["status", "start-qr", "cancel"] },
                    "rpId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_download",
            "op": "download",
            "domain": "download",
            "feature": "Per-Space Downloads Manager",
            "offlineCapable": false,
            "description": "List active/completed downloads or pause, resume, cancel, or reveal a download in Windows Explorer.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["list", "pause", "resume", "cancel", "reveal"] },
                    "spaceId": { "type": "string" },
                    "downloadId": { "type": "integer" }
                }
            }
        }),
        json!({
            "name": "lino_history",
            "op": "history",
            "domain": "history",
            "feature": "Per-Space Browsing History",
            "offlineCapable": true,
            "description": "Search, record, or clear per-Space browsing history in SQLite.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["search", "record", "clear"] },
                    "spaceId": { "type": "string" },
                    "query": { "type": "string" },
                    "url": { "type": "string" },
                    "title": { "type": "string" },
                    "limit": { "type": "integer" }
                }
            }
        }),
        json!({
            "name": "lino_import",
            "op": "import",
            "domain": "import",
            "feature": "Windows Browser & Bookmark Importer",
            "offlineCapable": true,
            "description": "Detect installed Windows Chrome/Edge/Brave/Firefox profiles, parse Chromium Bookmarks JSON or Netscape bookmarks.html, and import bookmarks/history into a Space.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["detect", "bookmarks-html", "bookmarks-chromium", "browser"] },
                    "source": { "type": "string", "enum": ["chrome", "edge", "brave", "firefox", "bookmarksHtml"] },
                    "spaceId": { "type": "string" },
                    "filePath": { "type": "string" },
                    "content": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_search",
            "op": "search",
            "domain": "search",
            "feature": "Search Engines & Omnibox",
            "offlineCapable": true,
            "description": "List built-in search engines & aliases (@g/@b/@ddg/@k/@p/@c/@gpt/@gem/@grok/@r/@x), build search URLs, or rank omnibox candidates.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["engines", "url", "omnibox"] },
                    "engine": { "type": "string" },
                    "query": { "type": "string" },
                    "spaceId": { "type": "string" }
                }
            }
        }),
        json!({
            "name": "lino_media",
            "op": "media",
            "domain": "media",
            "feature": "Floating Media Player & Picture-in-Picture",
            "offlineCapable": false,
            "description": "Inspect active media playback or trigger play-pause, mute, picture-in-picture, or relative seek.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["status", "play-pause", "mute", "pip", "seek"] },
                    "tabId": { "type": "string" },
                    "deltaSeconds": { "type": "number" }
                }
            }
        }),
        json!({
            "name": "lino_app",
            "op": "app",
            "domain": "app",
            "feature": "App Settings, Shortcuts, Onboarding & Updates",
            "offlineCapable": true,
            "description": "Query app/Chromium version, compare release semver, inspect/set global settings, list keyboard shortcuts, or run setup.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "action": { "type": "string", "enum": ["version", "info", "check-update", "shortcuts", "onboarding-status", "settings-get", "settings-set"] },
                    "candidateVersion": { "type": "string" },
                    "key": { "type": "string" },
                    "value": {}
                }
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_catalog_covers_all_21_domains_and_chromium_159() {
        let cat = build_cli_schema_catalog();
        assert_eq!(cat["schemaVersion"], "3.0.0");
        assert_eq!(cat["chromiumMajor"], "159");
        let tools = cat["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 21);
        for t in tools {
            assert!(t["name"].as_str().unwrap().starts_with("lino_"));
            assert!(t["inputSchema"]["type"] == "object");
        }
    }
}
