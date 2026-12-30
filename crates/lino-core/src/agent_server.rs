use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::adblock::SpacePrivacySettings;
use crate::agent::{
    diff_snapshots, validate_request_protocol, AgentError, AgentErrorCode, AgentFilePathPolicy,
    AgentSessionStore, AGENT_CLI_VERSION, AGENT_PIPE_NAME, AGENT_PROTOCOL_VERSION,
};
use crate::db::{LinoDatabase, SpaceRecord, TabRecord, TabType};
use crate::env::SpaceEnvironmentSettings;

/// Callback trait implemented by the C++20 CEF Host to execute page-level browser actions.
pub trait BrowserAutomationHost: Send + Sync {
    fn open_or_navigate(&self, space_id: Uuid, tab_id: Uuid, url: &str) -> Result<String, AgentError>;
    fn capture_snapshot(&self, tab_id: Uuid, options: &Value) -> Result<String, AgentError>;
    fn execute_page_action(&self, tab_id: Uuid, op: &str, params: &Value) -> Result<Value, AgentError>;
    fn bring_to_front_for_handoff(&self, reason: &str);
}

/// Complete Agent v2.2 request dispatcher shared by Named Pipe server, FFI bridge, and unit tests.
pub struct AgentDispatcher {
    db: Arc<Mutex<LinoDatabase>>,
    sessions: Arc<AgentSessionStore>,
    last_snapshots: Arc<Mutex<HashMap<Uuid, String>>>,
    host: Option<Arc<dyn BrowserAutomationHost>>,
}

impl AgentDispatcher {
    pub fn new(
        db: Arc<Mutex<LinoDatabase>>,
        sessions: Arc<AgentSessionStore>,
        host: Option<Arc<dyn BrowserAutomationHost>>,
    ) -> Self {
        Self {
            db,
            sessions,
            last_snapshots: Arc::new(Mutex::new(HashMap::new())),
            host,
        }
    }

    pub fn dispatch(&self, req: &Value) -> Value {
        if let Err(err) = validate_request_protocol(req) {
            return err.to_payload();
        }

        let session_id = req
            .get("session_id")
            .and_then(Value::as_str)
            .unwrap_or("s_default");
        let client_name = req
            .get("client_name")
            .and_then(Value::as_str)
            .unwrap_or("CLI");
        let takeover = req
            .get("takeover")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let op = req.get("op").and_then(Value::as_str).unwrap_or("");
        let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        let session = self.sessions.touch_session(session_id, client_name);

        let result = match op {
            "ping" | "status" => Ok(json!({
                "ok": true,
                "cli_version": AGENT_CLI_VERSION,
                "protocol_version": AGENT_PROTOCOL_VERSION,
                "pipe": AGENT_PIPE_NAME,
                "session_id": session.session_id,
            })),
            "session" => self.handle_session(session_id, &params),
            "space" => self.handle_space(session_id, &params),
            "open" | "goto" => self.handle_open(session_id, takeover, &params),
            "snapshot" => self.handle_snapshot(session_id, takeover, &params),
            "batch" => self.handle_batch(session_id, takeover, &params),
            "upload" => self.handle_upload(session_id, takeover, &params),
            "handoff" => {
                let reason = params
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("Human assistance requested");
                if let Some(h) = &self.host {
                    h.bring_to_front_for_handoff(reason);
                }
                Ok(json!({ "ok": true, "handoff": true, "reason": reason }))
            }
            "click" | "fill" | "type" | "drag" | "rightclick" | "click-xy" | "press" | "wait"
            | "get" | "find" | "screenshot" | "viewport" | "eval" | "frames" | "frame"
            | "dialog" | "logs" => self.handle_page_op(session_id, takeover, op, &params),
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported agent operation: '{op}'"),
            )),
        };

        match result {
            Ok(v) => v,
            Err(e) => e.to_payload(),
        }
    }

    fn handle_session(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("");
        match action {
            "close" => {
                let released = self.sessions.close_session(session_id);
                Ok(json!({
                    "ok": true,
                    "closed_session": session_id,
                    "released_tabs": released.len(),
                }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unknown session action: '{action}'"),
            )),
        }
    }

    fn handle_space(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("list");
        let db = self.db.lock().unwrap();
        match action {
            "list" => {
                let spaces = db.list_spaces().unwrap_or_default();
                let list: Vec<Value> = spaces
                    .iter()
                    .map(|s| {
                        let tab_count = db.list_tabs(s.id).map(|t| t.len()).unwrap_or(0);
                        json!({
                            "id": s.id.to_string(),
                            "name": s.name,
                            "emoji": s.emoji,
                            "ephemeral": s.is_ephemeral,
                            "tabs": tab_count,
                        })
                    })
                    .collect();
                Ok(json!({ "ok": true, "spaces": list }))
            }
            "bind" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing space name"))?;
                let spaces = db.list_spaces().unwrap_or_default();
                let found = spaces
                    .into_iter()
                    .find(|s| s.name.eq_ignore_ascii_case(name) || s.id.to_string() == name)
                    .ok_or_else(|| {
                        AgentError::new(
                            AgentErrorCode::SpaceNotFound,
                            format!("Space '{name}' not found"),
                        )
                    })?;
                self.sessions.bind_space(session_id, found.id);
                Ok(json!({ "ok": true, "bound_space_id": found.id.to_string(), "name": found.name }))
            }
            "create" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Agent Space")
                    .to_string();
                let ephemeral = params.get("ephemeral").and_then(Value::as_bool).unwrap_or(false);
                let id = Uuid::new_v4();
                let now = Utc::now();
                let mut env = SpaceEnvironmentSettings::default_for_space(id);
                env.is_ephemeral = ephemeral;
                env.is_isolation_enabled = true;
                let record = SpaceRecord {
                    id,
                    name: name.clone(),
                    emoji: if ephemeral { "🕶️".into() } else { "🤖".into() },
                    is_ephemeral: ephemeral,
                    created_at: now,
                    last_accessed_at: now,
                    env_settings: env,
                    privacy_settings: SpacePrivacySettings::default(),
                };
                db.upsert_space(&record).map_err(|e| {
                    AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string())
                })?;
                self.sessions.bind_space(session_id, id);
                Ok(json!({
                    "ok": true,
                    "space": { "id": id.to_string(), "name": name, "ephemeral": ephemeral }
                }))
            }
            "close" => {
                let sess = self.sessions.touch_session(session_id, "CLI");
                let Some(space_id) = sess.bound_space_id else {
                    return Err(AgentError::new(AgentErrorCode::SpaceRequired, "No space bound"));
                };
                let _ = db.delete_space(space_id);
                Ok(json!({ "ok": true, "closed_space_id": space_id.to_string() }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported space action: '{action}'"),
            )),
        }
    }

    fn require_bound_space(&self, session_id: &str) -> Result<Uuid, AgentError> {
        let sess = self.sessions.touch_session(session_id, "CLI");
        if let Some(id) = sess.bound_space_id {
            return Ok(id);
        }
        Err(AgentError::new(
            AgentErrorCode::SpaceRequired,
            "No Space bound to this session. Run `lino-agent space bind \"<name>\"` or `lino-agent space create \"<name>\" --ephemeral`.",
        ))
    }

    fn handle_open(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let space_id = self.require_bound_space(session_id)?;
        let url = params
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing url"))?;

        let sess = self.sessions.touch_session(session_id, "CLI");
        let tab_id = sess.active_tab_id.unwrap_or_else(Uuid::new_v4);
        self.sessions.acquire_tab_lease(session_id, tab_id, takeover)?;

        let now = Utc::now();
        {
            let db = self.db.lock().unwrap();
            let _ = db.upsert_tab(&TabRecord {
                id: tab_id,
                space_id,
                url: url.to_string(),
                saved_url: None,
                title: url.to_string(),
                tab_type: TabType::Normal,
                sort_order: now.timestamp_millis(),
                folder_id: None,
                is_frozen: false,
                created_at: now,
                last_accessed_at: now,
            });
        }

        let snapshot = if let Some(host) = &self.host {
            host.open_or_navigate(space_id, tab_id, url)?
        } else {
            format!("[tab:{tab_id}] {url}")
        };
        self.last_snapshots.lock().unwrap().insert(tab_id, snapshot.clone());

        if let Some(out) = params.get("out").and_then(Value::as_str) {
            let safe = AgentFilePathPolicy::validate_path(Path::new(out))?;
            std::fs::write(&safe, &snapshot)
                .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
            return Ok(json!({ "ok": true, "tab_id": tab_id.to_string(), "out": safe.to_string_lossy() }));
        }

        Ok(json!({
            "ok": true,
            "space_id": space_id.to_string(),
            "tab_id": tab_id.to_string(),
            "url": url,
            "snapshot": snapshot,
        }))
    }

    fn handle_snapshot(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let sess = self.sessions.touch_session(session_id, "CLI");
        let tab_id = sess
            .active_tab_id
            .ok_or_else(|| AgentError::new(AgentErrorCode::TabNotFound, "No active leased tab"))?;
        self.sessions.acquire_tab_lease(session_id, tab_id, takeover)?;

        let snap = if let Some(host) = &self.host {
            host.capture_snapshot(tab_id, params)?
        } else {
            self.last_snapshots
                .lock()
                .unwrap()
                .get(&tab_id)
                .cloned()
                .unwrap_or_default()
        };

        let prev = self.last_snapshots.lock().unwrap().insert(tab_id, snap.clone());
        Ok(json!({
            "ok": true,
            "tab_id": tab_id.to_string(),
            "snapshot": snap,
            "diff": prev.map(|p| diff_snapshots(&p, &snap)),
        }))
    }

    fn handle_batch(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let sess = self.sessions.touch_session(session_id, "CLI");
        let tab_id = sess
            .active_tab_id
            .ok_or_else(|| AgentError::new(AgentErrorCode::TabNotFound, "No active leased tab"))?;
        self.sessions.acquire_tab_lease(session_id, tab_id, takeover)?;

        let steps = params
            .get("steps")
            .and_then(Value::as_array)
            .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "batch requires steps array"))?;

        let mut results = Vec::with_capacity(steps.len());
        for step in steps {
            let op = step.get("op").and_then(Value::as_str).unwrap_or("");
            if op == "upload" {
                if let Some(fp) = step.get("file_path").or_else(|| step.get("path")).and_then(Value::as_str) {
                    let _ = AgentFilePathPolicy::validate_path(Path::new(fp))?;
                }
            }
            if let Some(host) = &self.host {
                results.push(host.execute_page_action(tab_id, op, step)?);
            } else {
                results.push(json!({ "op": op, "ok": true }));
            }
        }

        let prev = self.last_snapshots.lock().unwrap().get(&tab_id).cloned().unwrap_or_default();
        let next = if let Some(host) = &self.host {
            host.capture_snapshot(tab_id, &json!({}))?
        } else {
            prev.clone()
        };
        let diff = diff_snapshots(&prev, &next);
        self.last_snapshots.lock().unwrap().insert(tab_id, next);

        Ok(json!({
            "ok": true,
            "tab_id": tab_id.to_string(),
            "results": results,
            "diff": diff,
        }))
    }

    fn handle_upload(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let file_path = params
            .get("file_path")
            .and_then(Value::as_str)
            .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing file_path"))?;
        let safe = AgentFilePathPolicy::validate_path(Path::new(file_path))?;
        let mut sanitized = params.clone();
        sanitized["file_path"] = json!(safe.to_string_lossy());
        self.handle_page_op(session_id, takeover, "upload", &sanitized)
    }

    fn handle_page_op(
        &self,
        session_id: &str,
        takeover: bool,
        op: &str,
        params: &Value,
    ) -> Result<Value, AgentError> {
        if let Some(out) = params.get("out").and_then(Value::as_str) {
            let _ = AgentFilePathPolicy::validate_path(Path::new(out))?;
        }
        let sess = self.sessions.touch_session(session_id, "CLI");
        let tab_id = sess
            .active_tab_id
            .ok_or_else(|| AgentError::new(AgentErrorCode::TabNotFound, "No active leased tab"))?;
        self.sessions.acquire_tab_lease(session_id, tab_id, takeover)?;

        if let Some(host) = &self.host {
            host.execute_page_action(tab_id, op, params)
        } else {
            Ok(json!({ "ok": true, "op": op, "tab_id": tab_id.to_string() }))
        }
    }
}

/// Async Windows Named Pipe NDJSON server (`\\.\pipe\lino-agent`).
#[cfg(windows)]
pub async fn run_named_pipe_server(dispatcher: Arc<AgentDispatcher>) -> anyhow::Result<()> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::ServerOptions;

    let mut server = ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(AGENT_PIPE_NAME)?;

    loop {
        server.connect().await?;
        let connected = server;
        server = ServerOptions::new()
            .reject_remote_clients(true)
            .create(AGENT_PIPE_NAME)?;

        let disp = Arc::clone(&dispatcher);
        tokio::spawn(async move {
            let (read_half, mut write_half) = tokio::io::split(connected);
            let mut reader = BufReader::new(read_half);
            let mut line = String::new();
            while let Ok(n) = reader.read_line(&mut line).await {
                if n == 0 {
                    break;
                }
                let reply = match serde_json::from_str::<Value>(line.trim_end()) {
                    Ok(req) => disp.dispatch(&req),
                    Err(e) => AgentError::new(AgentErrorCode::InvalidParams, e.to_string()).to_payload(),
                };
                if let Ok(mut encoded) = serde_json::to_vec(&reply) {
                    encoded.push(b'\n');
                    if write_half.write_all(&encoded).await.is_err() {
                        break;
                    }
                    let _ = write_half.flush().await;
                }
                line.clear();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn end_to_end_space_create_open_and_batch_dispatch() {
        let db = Arc::new(Mutex::new(LinoDatabase::open_in_memory().unwrap()));
        let sessions = Arc::new(AgentSessionStore::new());
        let disp = AgentDispatcher::new(db, sessions, None);

        // 1. Opening without bound Space must return SPACE_REQUIRED
        let req_no_space = json!({
            "protocol_version": 2,
            "session_id": "s_1",
            "op": "open",
            "params": { "url": "https://example.com" }
        });
        assert_eq!(disp.dispatch(&req_no_space)["code"], "SPACE_REQUIRED");

        // 2. Create ephemeral Space and bind automatically
        let create_resp = disp.dispatch(&json!({
            "protocol_version": 2,
            "session_id": "s_1",
            "op": "space",
            "params": { "action": "create", "name": "Scratch", "ephemeral": true }
        }));
        assert_eq!(create_resp["ok"], true);
        assert_eq!(create_resp["space"]["ephemeral"], true);

        // 3. Open URL & run batch
        let open_resp = disp.dispatch(&req_no_space);
        assert_eq!(open_resp["ok"], true);

        let batch_resp = disp.dispatch(&json!({
            "protocol_version": 2,
            "session_id": "s_1",
            "op": "batch",
            "params": { "steps": [{ "op": "fill", "ref": "e1", "text": "hello" }, { "op": "click", "ref": "e2" }] }
        }));
        assert_eq!(batch_resp["ok"], true);
        assert_eq!(batch_resp["results"].as_array().unwrap().len(), 2);
    }
}
