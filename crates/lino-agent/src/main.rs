mod contract;
mod pipe_client;

use std::io::{self, BufRead, Write};

use anyhow::Result;
use clap::{Parser, Subcommand};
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
    about = "Lino Browser Windows AI Agent CLI & stdio MCP server (protocol v2.2)"
)]
struct Cli {
    /// Override session ID (defaults to LINO_SESSION or terminal/cwd hash)
    #[arg(long, global = true)]
    session: Option<String>,

    /// Claim a TAB_LOCKED tab owned by another session
    #[arg(long, global = true)]
    takeover: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Install lino-agent.exe into user PATH and refresh lino-browser/SKILL.md
    Setup,
    /// Run as a stdio JSON-RPC MCP server
    Mcp,
    /// Manage agent sessions (new / close / list)
    Session {
        action: String,
    },
    /// Manage Spaces (list / bind / create / close)
    Space {
        action: String,
        name: Option<String>,
        #[arg(long)]
        ephemeral: bool,
    },
    /// Open a URL in a leased tab and return semantic snapshot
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
    /// Navigate active leased tab to URL
    Goto {
        url: String,
    },
    /// Capture semantic snapshot of the active leased tab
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
    /// Execute a JSON array of batched actions and return incremental diff
    Batch {
        steps_json: String,
    },
    Click {
        r#ref: String,
    },
    Fill {
        r#ref: String,
        text: String,
    },
    Type {
        text: String,
        #[arg(long)]
        delay: Option<u64>,
    },
    Press {
        key: String,
    },
    Upload {
        r#ref: String,
        file_path: String,
    },
    Wait {
        condition: String,
        arg: Option<String>,
    },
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
    Eval {
        js: String,
    },
    Handoff {
        reason: String,
    },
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

fn run_mcp_stdio(client: &PipeClient, session: &str) -> Result<()> {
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
                "result": {
                    "tools": [
                        { "name": "lino_open", "description": "Open a URL in a Space-isolated leased tab and return semantic snapshot" },
                        { "name": "lino_snapshot", "description": "Read compact semantic tree with stable @eN refs" },
                        { "name": "lino_batch", "description": "Execute ordered click/fill/type/upload/frame/dialog actions" },
                        { "name": "lino_space", "description": "List, bind, create (--ephemeral), or close isolated Spaces" },
                        { "name": "lino_handoff", "description": "Bring Lino Browser forward for human takeover (CAPTCHA/2FA)" }
                    ]
                }
            }),
            "tools/call" => {
                let tool_name = req["params"]["name"].as_str().unwrap_or("");
                let args = req["params"]["arguments"].clone();
                let op = tool_name.strip_prefix("lino_").unwrap_or(tool_name);
                let payload = envelope(op, args, session, false);
                match client.send(&payload, true) {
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
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {}
            }),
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

    match cli.command {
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
        Commands::Mcp => return run_mcp_stdio(&client, &session),
        Commands::Session { action } => {
            if action == "new" {
                println!("s_{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                return Ok(());
            }
            let resp = client.send(&envelope("session", json!({ "action": action }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Space { action, name, ephemeral } => {
            let resp = client.send(
                &envelope("space", json!({ "action": action, "name": name, "ephemeral": ephemeral }), &session, cli.takeover),
                true,
            )?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Open { url, read, lite, detail, scope, out } => {
            let resp = client.send(
                &envelope("open", json!({ "url": url, "read": read, "lite": lite, "detail": detail, "scope": scope, "out": out }), &session, cli.takeover),
                true,
            )?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Goto { url } => {
            let resp = client.send(&envelope("goto", json!({ "url": url }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Snapshot { read, lite, detail, scope, out } => {
            let resp = client.send(
                &envelope("snapshot", json!({ "read": read, "lite": lite, "detail": detail, "scope": scope, "out": out }), &session, cli.takeover),
                true,
            )?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Batch { steps_json } => {
            let steps: Value = serde_json::from_str(&steps_json)?;
            let resp = client.send(&envelope("batch", json!({ "steps": steps }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Click { r#ref } => {
            let resp = client.send(&envelope("click", json!({ "ref": r#ref }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Fill { r#ref, text } => {
            let resp = client.send(&envelope("fill", json!({ "ref": r#ref, "text": text }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Type { text, delay } => {
            let resp = client.send(&envelope("type", json!({ "text": text, "delay": delay }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Press { key } => {
            let resp = client.send(&envelope("press", json!({ "key": key }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Upload { r#ref, file_path } => {
            let resp = client.send(&envelope("upload", json!({ "ref": r#ref, "file_path": file_path }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Wait { condition, arg } => {
            let resp = client.send(&envelope("wait", json!({ "condition": condition, "arg": arg }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Screenshot { annotate, scope, full_page, out } => {
            let resp = client.send(
                &envelope("screenshot", json!({ "annotate": annotate, "scope": scope, "full_page": full_page, "out": out }), &session, cli.takeover),
                true,
            )?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Eval { js } => {
            let resp = client.send(&envelope("eval", json!({ "js": js }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
        Commands::Handoff { reason } => {
            let resp = client.send(&envelope("handoff", json!({ "reason": reason }), &session, cli.takeover), true)?;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }
    }

    Ok(())
}
