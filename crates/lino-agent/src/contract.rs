use std::path::{Path, PathBuf};

use lino_core::agent::{AGENT_CLI_VERSION, AGENT_PROTOCOL_VERSION};

pub const SKILL_PROMPT_WIN: &str = r#"---
name: lino-browser
description: Control Lino Browser via `lino-agent` v2.2 (parallel-safe, compact semantic tree, low-token, Space-isolated). Trigger whenever the user asks to open, browse, click, fill, read, inspect, or automate web pages in Lino.
---

# Lino Browser for Windows (`lino-agent` v2.2)
Use `lino-agent.exe` (installed at `%LOCALAPPDATA%\Lino\bin\lino-agent.exe`).
1. **Parallel-safe sessions**: Each MCP connection and terminal (`WT_SESSION` / agent env) gets its own session & tab leases automatically. For parallel subagents sharing one shell, set `LINO_SESSION` via `lino-agent session new` per worker (and `lino-agent session close` when done). Pass `--takeover` only when intentionally claiming a `TAB_LOCKED` tab.
2. **Space**: If a command returns `SPACE_REQUIRED`, ask the user which Space to use, then run `lino-agent space bind "<name>"`. Use `lino-agent space create "<name>" --ephemeral` for isolated scratch cookies and `lino-agent space close` to clean it up.
3. **Navigate + Semantic Snapshot**: `lino-agent open <url>` (or `goto <url>`) opens a dedicated leased tab and returns a compact semantic tree with stable `@eN` refs + inline context. Use `--read`, `--lite`, `--detail interactive|full`, `--scope <css|ref>`, or `--out %TEMP%\...` (file writes/uploads are strictly restricted to `%TEMP%` and `%USERPROFILE%\Downloads`).
4. **Act in batches**: `lino-agent batch '[{"op":"fill","ref":"e2","text":"..."},{"op":"click","ref":"e3"}]'` — returns incremental diff, supports ordered `frame`/`dialog`/`upload` steps, `lino-agent upload <ref> %TEMP%\file`, `type` (`--delay`), `drag`, `rightclick`, `click-xy`, `press "Control+a"`, and inner scroll containers.
5. **Smart Waits & Inspect**: `lino-agent wait network_idle|hidden|text_gone|url|fn|<ms> [arg]`; `lino-agent get <ref>`; `lino-agent find role button --name "Submit" --click`; `lino-agent screenshot --annotate|--scope <ref>|--full-page`; `lino-agent downloads`; `lino-agent viewport mobile|desktop|WxH`; `lino-agent eval '<js>'`.
6. **Iframes, Dialogs, Logs & Handoff**: `lino-agent frames` + `frame f1`; `lino-agent dialog accept|dismiss`; `lino-agent logs --kind network --level error`; `lino-agent handoff "Please solve CAPTCHA/2FA"` to bring Lino forward and ask the user to take over.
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
    fn installs_skill_into_universal_and_detected_client_dirs() {
        let tmp = std::env::temp_dir().join(format!("lino-skill-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(tmp.join(".claude")).unwrap();
        let installed = install_or_update_skills(&tmp);
        assert!(installed.iter().any(|p| p.ends_with(".agents/skills/lino-browser/SKILL.md")));
        assert!(installed.iter().any(|p| p.ends_with(".claude/skills/lino-browser/SKILL.md")));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
