use std::path::{Path, PathBuf};

use lino_core::agent::{AGENT_CLI_VERSION, AGENT_PROTOCOL_VERSION};

pub const SKILL_PROMPT_WIN: &str = r#"---
name: lino-browser
description: Full structured AI control of Lino Browser Windows via `lino-agent` v3.0 (Chromium 159, 14-dimension kernel anti-detect, per-Space sing-box proxy, all 19 browser features as JSON CLI & MCP tools). Trigger whenever the user asks to browse, automate, manage Spaces/fingerprints/proxies/extensions/userscripts/passwords/bookmarks/downloads/media in Lino.
---

# Lino Browser for Windows (`lino-agent` v3.0 — Full Structured AI Control Plane)
Use `lino-agent.exe` (installed at `%LOCALAPPDATA%\Lino\bin\lino-agent.exe`). Every command returns strict JSON (`{"ok": true|false, ...}`).

1. **Discover all 21 feature domains & JSON Schemas**: Run `lino-agent schema` (or `lino-agent schema --domain env|proxy|tab|password|...`).
2. **Structured JSON direct invocation (recommended for AI)**:
   - `lino-agent call <domain.action> '<json>'` (or `echo '{"op":"...","params":{...}}' | lino-agent call --stdin`).
   - Add `--local` for stateless/DB-backed ops (`env.presets`, `env.kernel-config`, `env.rotate-seed`, `proxy.parse`, `proxy.build-config`, `adblock.sanitize-url`, `userscript.parse`, `password.import-csv`, `import.bookmarks-html`, `search.engines`, `zoom.set`, `app.version`).
3. **14-Dimension Anti-Detect & Per-Space Proxy**:
   - `lino-agent space create "Ops" --ephemeral`
   - `lino-agent call env.set '{"devicePresetId":"win11-rtx4060-16c","webgpuMode":"matchPreset","fontIsolationEnabled":true,"timezone":"Asia/Tokyo"}'`
   - `lino-agent env rotate-seed`
   - `lino-agent call proxy.bind '{"bindingKind":"node","payload":"vless://..."}'`
4. **Parallel-Safe Page Automation (v2.2 compatible)**:
   - `lino-agent open <url>`, `snapshot`, `batch '[...]'`, `click`, `fill`, `upload`, `wait`, `screenshot`, `eval`, `handoff "<reason>"`.
   - File writes (`--out`) & uploads are strictly restricted to `%TEMP%` and `%USERPROFILE%\Downloads`.
5. **All Browser Features CLI-ized**: `space`, `env`, `proxy`, `tab`, `page`, `zoom`, `find-in-page`, `adblock`, `privacy`, `extension`, `userscript`, `password`, `passkey`, `download`, `history`, `import`, `search`, `media`, `app`, `session`, `mcp`.
"#;

const CLIENT_SKILL_DIRS: &[(&str, &str)] = &[
    (".claude", ".claude/skills"),
    (".codex", ".codex/skills"),
    (".cursor", ".cursor/skills"),
    (".gemini/antigravity", ".gemini/antigravity/skills"),
    (".openclaw", ".openclaw/skills"),
];

pub fn cli_version() -> &'static str {
    AGENT_CLI_VERSION
}

pub fn protocol_version() -> u32 {
    AGENT_PROTOCOL_VERSION
}

pub fn default_session_id() -> String {
    if let Ok(explicit) = std::env::var("LINO_SESSION") {
        if !explicit.is_empty() {
            return explicit;
        }
    }
    let isolation_keys = [
        "CLAUDE_SESSION_ID",
        "CODEX_THREAD_ID",
        "CURSOR_SESSION_ID",
        "WT_SESSION",
        "WEZTERM_PANE",
        "TERM_SESSION_ID",
        "TMUX_PANE",
    ];
    let mut seed = std::env::current_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    for key in isolation_keys {
        if let Ok(val) = std::env::var(key) {
            if !val.is_empty() {
                seed.push('|');
                seed.push_str(key);
                seed.push('=');
                seed.push_str(&val);
            }
        }
    }
    let mut hash: u64 = 14_695_981_039_346_656_037;
    for b in seed.as_bytes() {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(1_099_511_628_211);
    }
    format!("s_{:08x}", hash & 0xFFFF_FFFF)
}

pub fn default_client_name() -> String {
    if let Ok(custom) = std::env::var("LINO_AGENT_NAME") {
        if !custom.is_empty() {
            return custom;
        }
    }
    if std::env::var("CLAUDECODE").is_ok() || std::env::var("CLAUDE_SESSION_ID").is_ok() {
        return "Claude".into();
    }
    if std::env::var("CODEX_THREAD_ID").is_ok() || std::env::var("CODEX_SANDBOX").is_ok() {
        return "Codex".into();
    }
    if std::env::var("CURSOR_SESSION_ID").is_ok() || std::env::var("CURSOR_TRACE_ID").is_ok() {
        return "Cursor".into();
    }
    "CLI".into()
}

pub fn user_home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    if let Ok(p) = std::env::var("USERPROFILE") {
        return Some(PathBuf::from(p));
    }
    std::env::var("HOME").ok().map(PathBuf::from)
}

pub fn install_or_update_skills(home: &Path) -> Vec<PathBuf> {
    let mut roots = vec![home.join(".agents").join("skills")];
    for (detect, rel) in CLIENT_SKILL_DIRS {
        if home.join(detect).is_dir() {
            roots.push(home.join(rel));
        }
    }
    let gemini_cfg = home.join(".gemini/config/skills/lino-browser/SKILL.md");
    if gemini_cfg.is_file() {
        roots.push(home.join(".gemini/config/skills"));
    }

    let mut installed = Vec::new();
    for root in roots {
        let target = root.join("lino-browser").join("SKILL.md");
        if let Some(parent) = target.parent() {
            if std::fs::create_dir_all(parent).is_ok()
                && std::fs::write(&target, SKILL_PROMPT_WIN).is_ok()
            {
                installed.push(target);
            }
        }
    }
    installed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_v3_skill_into_universal_and_detected_client_dirs() {
        let tmp = std::env::temp_dir().join(format!("lino-skill-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join(".claude")).unwrap();
        let installed = install_or_update_skills(&tmp);
        assert!(installed.iter().any(|p| p.ends_with(".agents/skills/lino-browser/SKILL.md")));
        assert!(installed.iter().any(|p| p.ends_with(".claude/skills/lino-browser/SKILL.md")));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
