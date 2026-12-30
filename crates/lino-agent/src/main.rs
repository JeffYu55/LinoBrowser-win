mod contract;
mod pipe_client;

use std::io::{self, BufRead, Read, Write};
use std::sync::{Arc, Mutex};

use anyhow::Result;
use clap::{Parser, Subcommand};
use lino_core::agent::AgentSessionStore;
use lino_core::agent_server::AgentDispatcher;
use lino_core::cli_schema::{build_cli_schema_catalog, build_mcp_tool_definitions};
use lino_core::db::LinoDatabase;
use serde_json::{json, Value};

use crate::contract::{
    cli_version, default_client_name, default_session_id, install_or_update_skills,
    protocol_version, user_home_dir,
};
use crate::pipe_client::PipeClient;

#[derive(Parser)]
#[command(
    name = "lino-agent",
    version = lino_core::agent::AGENT_CLI_VERSION,
    about = "Lino Browser Windows v3.0 — Full Structured AI CLI & stdio MCP Control Plane (All 19 Features)"
)]
struct Cli {
    /// Override session ID (defaults to LINO_SESSION or terminal/cwd hash)
    #[arg(long, global = true)]
    session: Option<String>,

    /// Claim a TAB_LOCKED tab owned by another session
    #[arg(long, global = true)]
    takeover: bool,

    /// Execute directly against local SQLite / Rust engine without launching Lino.exe GUI
    #[arg(long, global = true)]
    local: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print full machine-readable JSON Schema catalog for all 21 domains (offline)
    Schema {
        #[arg(long)]
        domain: Option<String>,
    },
    /// Universal structured AI invocation: `lino-agent call <domain.action> '<json>'` or `--stdin`
    Call {
        /// Dotted operation (e.g. `env.set`, `proxy.parse`, `tab.freeze`, `adblock.sanitize-url`)
        op: Option<String>,
        /// JSON object of parameters (defaults to `{}`)
        params_json: Option<String>,
        /// Read full `{"op":"...","params":{...}}` JSON envelope from stdin
        #[arg(long)]
        stdin: bool,
    },
    /// Install lino-agent.exe skills across AI agent directories
    Setup,
    /// Run as a stdio JSON-RPC MCP server exposing all 21 structured tools
    Mcp,
    /// Manage agent sessions (`new` / `info` / `close`)
    Session { action: String },
    /// Manage isolated Spaces (`list` / `get` / `create` / `bind` / `delete` / `close`)
    Space {
        action: String,
        name: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
        #[arg(long)]
        preset: Option<String>,
        #[arg(long)]
        emoji: Option<String>,
        #[arg(long)]
        ephemeral: bool,
    },
    /// Manage 14-dimension kernel anti-detect environment (`presets` / `get` / `set` / `rotate-seed` / `kernel-config`)
    Env {
        action: String,
        #[arg(long)]
        space_id: Option<String>,
        #[arg(long)]
        params_json: Option<String>,
    },
    /// Manage sing-box proxies & chains (`parse` / `build-config` / `bind` / `status` / `test` / `geoip`)
    Proxy {
        action: String,
        payload: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
        #[arg(long)]
        binding_kind: Option<String>,
    },
    /// Manage tabs, folders, split view & 3-state freeze (`list` / `open` / `freeze` / `unfreeze` / `pin` / `fav` / `discard` / `split`)
    Tab {
        action: String,
        target: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
    },
    /// Per-host page zoom (`get` / `set` / `in` / `out` / `reset`)
    Zoom {
        action: String,
        host: String,
        #[arg(long)]
        factor: Option<f64>,
    },
    /// Find in page (`search` / `next` / `prev` / `clear`)
    FindInPage {
        action: String,
        query: Option<String>,
    },
    /// AdBlock & Link Sanitizer (`status` / `set` / `allow-domain` / `disallow-domain` / `sanitize-url`)
    Adblock {
        action: String,
        target: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
    },
    /// Privacy, Cookies & Site Data (`get` / `set` / `clear-data`)
    Privacy {
        action: String,
        #[arg(long)]
        space_id: Option<String>,
        #[arg(long)]
        params_json: Option<String>,
    },
    /// Per-Space Chrome MV3 Extensions (`list` / `install` / `enable` / `disable` / `remove`)
    Extension {
        action: String,
        target: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
    },
    /// Userscripts (`list` / `parse` / `install` / `enable` / `disable` / `remove` / `match-check`)
    Userscript {
        action: String,
        source_or_file: Option<String>,
        #[arg(long)]
        url: Option<String>,
    },
    /// Windows DPAPI Password Vault (`list` / `save` / `delete` / `import-csv` / `export-csv`)
    Password {
        action: String,
        input: Option<String>,
        #[arg(long)]
        reveal: bool,
    },
    /// Hybrid Passkeys via lino-cable WinRT BLE (`status` / `start-qr` / `cancel`)
    Passkey {
        action: String,
        #[arg(long)]
        rp_id: Option<String>,
    },
    /// Downloads manager (`list` / `pause` / `resume` / `cancel` / `reveal`)
    Download {
        action: String,
        download_id: Option<u64>,
    },
    /// Per-Space Browsing History (`search` / `record` / `clear`)
    History {
        action: String,
        query_or_url: Option<String>,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        space_id: Option<String>,
        #[arg(long)]
        limit: Option<u64>,
    },
    /// Windows Browser & HTML Bookmark Importer (`detect` / `bookmarks-html` / `bookmarks-chromium` / `browser`)
    Import {
        action: String,
        file_or_content: Option<String>,
    },
    /// Search engines & Omnibox (`engines` / `url` / `omnibox`)
    Search {
        action: String,
        query: Option<String>,
        #[arg(long)]
        engine: Option<String>,
    },
    /// Floating media player & PiP (`status` / `play-pause` / `mute` / `pip` / `seek`)
    Media {
        action: String,
        #[arg(long)]
        delta_seconds: Option<f64>,
    },
    /// App version, updates, settings & shortcuts (`version` / `info` / `check-update` / `shortcuts`)
    App {
        action: String,
        arg: Option<String>,
    },
    // ---- Backwards-compatible v2.2 top-level page commands ----
    Open {
        url: String,
        #[arg(long)]
        read: bool,
        #[arg(long)]
        lite: bool,
        #[arg(long)]
        detail: Option<String>,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        out: Option<String>,
    },
    Goto { url: String },
    Snapshot {
        #[arg(long)]
        read: bool,
        #[arg(long)]
        lite: bool,
        #[arg(long)]
        detail: Option<String>,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        out: Option<String>,
    },
    Batch { steps_json: String },
    Click { r#ref: String },
    Fill { r#ref: String, text: String },
    Type {
        text: String,
        #[arg(long)]
        delay: Option<u64>,
    },
    Press { key: String },
    Upload { r#ref: String, file_path: String },
    Wait { condition: String, arg: Option<String> },
    Screenshot {
        #[arg(long)]
        annotate: bool,
        #[arg(long)]
        scope: Option<String>,
        #[arg(long)]
        full_page: bool,
        #[arg(long)]
        out: Option<String>,
    },
    Eval { js: String },
    Handoff { reason: String },
}

fn envelope(op: &str, params: Value, session: &str, takeover: bool) -> Value {
    json!({
        "cli_version": cli_version(),
        "protocol_version": protocol_version(),
        "session_id": session,
        "client_name": default_client_name(),
        "takeover": takeover,
        "op": op,
        "params": params,
    })
}

fn build_local_dispatcher() -> Result<AgentDispatcher> {
    let db_path = lino_core::app_data_dir().join("lino.db");
    let db = LinoDatabase::open(&db_path)?;
    Ok(AgentDispatcher::new(
        Arc::new(Mutex::new(db)),
        Arc::new(AgentSessionStore::new()),
        None,
    ))
}

fn is_offline_capable_op(op: &str) -> bool {
    let domain = op.split('.').next().unwrap_or(op);
    matches!(
        domain,
        "schema"
            | "capabilities"
            | "env"
            | "proxy"
            | "zoom"
            | "adblock"
            | "privacy"
            | "userscript"
            | "password"
            | "import"
            | "search"
            | "app"
            | "history"
            | "space"
    )
}

fn dispatch_request(client: &PipeClient, payload: &Value, force_local: bool) -> Result<Value> {
    let op = payload.get("op").and_then(Value::as_str).unwrap_or("");
    if force_local {
        let local = build_local_dispatcher()?;
        return Ok(local.dispatch(payload));
    }
    match client.send(payload, !is_offline_capable_op(op)) {
        Ok(resp) => Ok(resp),
        Err(pipe_err) => {
            if is_offline_capable_op(op) {
                let local = build_local_dispatcher()?;
                return Ok(local.dispatch(payload));
            }
            Err(pipe_err)
        }
    }
}

fn read_file_if_exists(raw: Option<String>) -> Option<String> {
    let s = raw?;
    let p = std::path::Path::new(&s);
    if p.is_file() {
        std::fs::read_to_string(p).ok().or(Some(s))
    } else {
        Some(s)
    }
}

fn run_mcp_stdio(client: &PipeClient, session: &str, force_local: bool) -> Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line_res in stdin.lock().lines() {
        let line = line_res?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                writeln!(stdout, "{err}")?;
                stdout.flush()?;
                continue;
            }
        };

        let id = req.get("id").cloned().unwrap_or(Value::Null);
        let method = req.get("method").and_then(Value::as_str).unwrap_or("");
        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "serverInfo": { "name": "lino-agent-win", "version": cli_version() },
                    "capabilities": { "tools": {} }
                }
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": build_mcp_tool_definitions() }
            }),
            "tools/call" => {
                let tool_name = req["params"]["name"].as_str().unwrap_or("");
                let args = req["params"]["arguments"].clone();
                let op = tool_name
                    .strip_prefix("lino_")
                    .unwrap_or(tool_name)
                    .replace('_', "-");
                let payload = envelope(&op, args, session, false);
                match dispatch_request(client, &payload, force_local) {
                    Ok(result) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": result.to_string() }]
                        }
                    }),
                    Err(e) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "isError": true,
                            "content": [{ "type": "text", "text": e.to_string() }]
                        }
                    }),
                }
            }
            _ => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        };

        writeln!(stdout, "{resp}")?;
        stdout.flush()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let session = cli.session.unwrap_or_else(default_session_id);
    let client = PipeClient::default();

    let payload = match cli.command {
        Commands::Schema { domain } => {
            let mut catalog = build_cli_schema_catalog();
            if let Some(d) = domain {
                if let Some(tools) = catalog["tools"].as_array() {
                    let filtered: Vec<Value> = tools
                        .iter()
                        .filter(|t| t["domain"].as_str() == Some(d.as_str()))
                        .cloned()
                        .collect();
                    catalog["tools"] = json!(filtered);
                }
            }
            println!("{}", serde_json::to_string_pretty(&catalog)?);
            return Ok(());
        }
        Commands::Setup => {
            if let Some(home) = user_home_dir() {
                let installed = install_or_update_skills(&home);
                let out = json!({
                    "ok": true,
                    "cli_version": cli_version(),
                    "protocol_version": protocol_version(),
                    "skills_installed": installed,
                });
                println!("{}", serde_json::to_string_pretty(&out)?);
            }
            return Ok(());
        }
        Commands::Mcp => return run_mcp_stdio(&client, &session, cli.local),
        Commands::Call { op, params_json, stdin } => {
            if stdin {
                let mut buf = String::new();
                io::stdin().read_to_string(&mut buf)?;
                let raw: Value = serde_json::from_str(&buf)?;
                let op_str = raw.get("op").and_then(Value::as_str).unwrap_or("");
                let params = raw.get("params").cloned().unwrap_or_else(|| json!({}));
                envelope(op_str, params, &session, cli.takeover)
            } else {
                let op_str = op.unwrap_or_else(|| "schema.get".into());
                let params: Value = match params_json {
                    Some(raw) => serde_json::from_str(&raw)?,
                    None => json!({}),
                };
                envelope(&op_str, params, &session, cli.takeover)
            }
        }
        Commands::Session { action } => {
            if action == "new" {
                println!(
                    "{}",
                    json!({ "ok": true, "session_id": format!("s_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]) })
                );
                return Ok(());
            }
            envelope("session", json!({ "action": action }), &session, cli.takeover)
        }
        Commands::Space { action, name, space_id, preset, emoji, ephemeral } => envelope(
            "space",
            json!({ "action": action, "name": name, "spaceId": space_id, "devicePresetId": preset, "emoji": emoji, "ephemeral": ephemeral }),
            &session,
            cli.takeover,
        ),
        Commands::Env { action, space_id, params_json } => {
            let mut params: Value = match params_json {
                Some(raw) => serde_json::from_str(&raw)?,
                None => json!({}),
            };
            if let Some(obj) = params.as_object_mut() {
                obj.insert("action".into(), json!(action));
                if let Some(sid) = space_id {
                    obj.insert("spaceId".into(), json!(sid));
                }
            }
            envelope("env", params, &session, cli.takeover)
        }
        Commands::Proxy { action, payload, space_id, binding_kind } => envelope(
            "proxy",
            json!({ "action": action, "payload": payload, "spaceId": space_id, "bindingKind": binding_kind }),
            &session,
            cli.takeover,
        ),
        Commands::Tab { action, target, space_id } => envelope(
            "tab",
            json!({ "action": action, "tabId": target, "url": target, "spaceId": space_id }),
            &session,
            cli.takeover,
        ),
        Commands::Zoom { action, host, factor } => {
            envelope("zoom", json!({ "action": action, "host": host, "factor": factor }), &session, cli.takeover)
        }
        Commands::FindInPage { action, query } => {
            envelope("find-in-page", json!({ "action": action, "query": query }), &session, cli.takeover)
        }
        Commands::Adblock { action, target, space_id } => envelope(
            "adblock",
            json!({ "action": action, "url": target, "domain": target, "spaceId": space_id }),
            &session,
            cli.takeover,
        ),
        Commands::Privacy { action, space_id, params_json } => {
            let mut params: Value = match params_json {
                Some(raw) => serde_json::from_str(&raw)?,
                None => json!({}),
            };
            if let Some(obj) = params.as_object_mut() {
                obj.insert("action".into(), json!(action));
                if let Some(sid) = space_id {
                    obj.insert("spaceId".into(), json!(sid));
                }
            }
            envelope("privacy", params, &session, cli.takeover)
        }
        Commands::Extension { action, target, space_id } => envelope(
            "extension",
            json!({ "action": action, "path": target, "extensionId": target, "spaceId": space_id }),
            &session,
            cli.takeover,
        ),
        Commands::Userscript { action, source_or_file, url } => envelope(
            "userscript",
            json!({ "action": action, "source": read_file_if_exists(source_or_file), "url": url }),
            &session,
            cli.takeover,
        ),
        Commands::Password { action, input, reveal } => envelope(
            "password",
            json!({ "action": action, "csvText": read_file_if_exists(input), "reveal": reveal }),
            &session,
            cli.takeover,
        ),
        Commands::Passkey { action, rp_id } => {
            envelope("passkey", json!({ "action": action, "rpId": rp_id }), &session, cli.takeover)
        }
        Commands::Download { action, download_id } => {
            envelope("download", json!({ "action": action, "downloadId": download_id }), &session, cli.takeover)
        }
        Commands::History { action, query_or_url, title, space_id, limit } => envelope(
            "history",
            json!({ "action": action, "query": query_or_url, "url": query_or_url, "title": title, "spaceId": space_id, "limit": limit }),
            &session,
            cli.takeover,
        ),
        Commands::Import { action, file_or_content } => envelope(
            "import",
            json!({ "action": action, "content": read_file_if_exists(file_or_content) }),
            &session,
            cli.takeover,
        ),
        Commands::Search { action, query, engine } => {
            envelope("search", json!({ "action": action, "query": query, "engine": engine }), &session, cli.takeover)
        }
        Commands::Media { action, delta_seconds } => {
            envelope("media", json!({ "action": action, "deltaSeconds": delta_seconds }), &session, cli.takeover)
        }
        Commands::App { action, arg } => {
            envelope("app", json!({ "action": action, "candidateVersion": arg }), &session, cli.takeover)
        }
        Commands::Open { url, read, lite, detail, scope, out } => envelope(
            "open",
            json!({ "url": url, "read": read, "lite": lite, "detail": detail, "scope": scope, "out": out }),
            &session,
            cli.takeover,
        ),
        Commands::Goto { url } => envelope("goto", json!({ "url": url }), &session, cli.takeover),
        Commands::Snapshot { read, lite, detail, scope, out } => envelope(
            "snapshot",
            json!({ "read": read, "lite": lite, "detail": detail, "scope": scope, "out": out }),
            &session,
            cli.takeover,
        ),
        Commands::Batch { steps_json } => {
            let steps: Value = serde_json::from_str(&steps_json)?;
            envelope("batch", json!({ "steps": steps }), &session, cli.takeover)
        }
        Commands::Click { r#ref } => envelope("click", json!({ "ref": r#ref }), &session, cli.takeover),
        Commands::Fill { r#ref, text } => envelope("fill", json!({ "ref": r#ref, "text": text }), &session, cli.takeover),
        Commands::Type { text, delay } => envelope("type", json!({ "text": text, "delay": delay }), &session, cli.takeover),
        Commands::Press { key } => envelope("press", json!({ "key": key }), &session, cli.takeover),
        Commands::Upload { r#ref, file_path } => {
            envelope("upload", json!({ "ref": r#ref, "file_path": file_path }), &session, cli.takeover)
        }
        Commands::Wait { condition, arg } => {
            envelope("wait", json!({ "condition": condition, "arg": arg }), &session, cli.takeover)
        }
        Commands::Screenshot { annotate, scope, full_page, out } => envelope(
            "screenshot",
            json!({ "annotate": annotate, "scope": scope, "full_page": full_page, "out": out }),
            &session,
            cli.takeover,
        ),
        Commands::Eval { js } => envelope("eval", json!({ "js": js }), &session, cli.takeover),
        Commands::Handoff { reason } => envelope("handoff", json!({ "reason": reason }), &session, cli.takeover),
    };

    let resp = dispatch_request(&client, &payload, cli.local)?;
    println!("{}", serde_json::to_string_pretty(&resp)?);
    Ok(())
}
