use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

pub const AGENT_CLI_VERSION: &str = "3.0";
pub const AGENT_PROTOCOL_VERSION: u32 = 3;
pub const AGENT_MIN_PROTOCOL_VERSION: u32 = 2;
pub const AGENT_PIPE_NAME: &str = r"\\.\pipe\lino-agent";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AgentErrorCode {
    #[serde(rename = "SPACE_REQUIRED")]
    SpaceRequired,
    #[serde(rename = "SPACE_NOT_FOUND")]
    SpaceNotFound,
    #[serde(rename = "TAB_NOT_FOUND")]
    TabNotFound,
    #[serde(rename = "TAB_LOCKED")]
    TabLocked,
    #[serde(rename = "FRAME_NOT_FOUND")]
    FrameNotFound,
    #[serde(rename = "REF_STALE")]
    RefStale,
    #[serde(rename = "DIALOG_PENDING")]
    DialogPending,
    #[serde(rename = "NAVIGATION_FAILED")]
    NavigationFailed,
    #[serde(rename = "INVALID_PARAMS")]
    InvalidParams,
    #[serde(rename = "TIMEOUT")]
    Timeout,
    #[serde(rename = "UNAUTHORIZED")]
    Unauthorized,
    #[serde(rename = "HOST_UNAVAILABLE")]
    HostUnavailable,
    #[serde(rename = "CLI_OUTDATED")]
    CliOutdated,
    #[serde(rename = "EXECUTION_FAILED")]
    ExecutionFailed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentError {
    pub code: AgentErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_command: Option<String>,
}

impl AgentError {
    pub fn new(code: AgentErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            required_version: None,
            update_command: None,
        }
    }

    pub fn to_payload(&self) -> Value {
        let mut obj = json!({
            "ok": false,
            "code": self.code,
            "message": self.message,
        });
        if let Some(v) = &self.required_version {
            obj["required_version"] = json!(v);
        }
        if let Some(c) = &self.update_command {
            obj["update_command"] = json!(c);
        }
        obj
    }
}

/// Strict filesystem allow-list for Agent file writes (`--out`) and uploads (`upload`).
/// On Windows, restricts all paths to `%TEMP%` and `%USERPROFILE%\Downloads` after canonicalization.
pub struct AgentFilePathPolicy;

impl AgentFilePathPolicy {
    pub fn allowed_roots() -> Vec<PathBuf> {
        let mut roots = vec![std::env::temp_dir()];
        #[cfg(windows)]
        if let Ok(profile) = std::env::var("USERPROFILE") {
            roots.push(PathBuf::from(profile).join("Downloads"));
        }
        #[cfg(not(windows))]
        if let Ok(home) = std::env::var("HOME") {
            roots.push(PathBuf::from(home).join("Downloads"));
        }

        roots
            .into_iter()
            .filter_map(|p| {
                let _ = std::fs::create_dir_all(&p);
                dunce::canonicalize(&p).ok().or(Some(p))
            })
            .collect()
    }

    pub fn validate_path(raw: &Path) -> Result<PathBuf, AgentError> {
        let roots = Self::allowed_roots();
        let canonical = if raw.exists() {
            dunce::canonicalize(raw)
        } else {
            let parent = raw.parent().ok_or_else(|| {
                AgentError::new(AgentErrorCode::InvalidParams, "Path has no parent directory")
            })?;
            let canon_parent = dunce::canonicalize(parent).map_err(|e| {
                AgentError::new(
                    AgentErrorCode::InvalidParams,
                    format!("Parent directory does not exist: {e}"),
                )
            })?;
            let fname = raw.file_name().ok_or_else(|| {
                AgentError::new(AgentErrorCode::InvalidParams, "Missing file name")
            })?;
            Ok(canon_parent.join(fname))
        }
        .map_err(|e| {
            AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Failed to resolve path: {e}"),
            )
        })?;

        if roots.iter().any(|root| canonical.starts_with(root)) {
            Ok(canonical)
        } else {
            Err(AgentError::new(
                AgentErrorCode::Unauthorized,
                "Agent file access is strictly restricted to %TEMP% and Downloads.",
            ))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentSession {
    pub session_id: String,
    pub client_name: String,
    pub bound_space_id: Option<Uuid>,
    pub active_tab_id: Option<Uuid>,
    pub leased_tabs: Vec<Uuid>,
    pub last_seen_at: DateTime<Utc>,
}

/// Manages parallel-safe agent sessions and exclusive tab leases (mirrors macOS `AgentSessionStore`).
#[derive(Default)]
pub struct AgentSessionStore {
    sessions: Arc<Mutex<HashMap<String, AgentSession>>>,
    tab_owners: Arc<Mutex<HashMap<Uuid, String>>>,
}

impl AgentSessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn touch_session(&self, session_id: &str, client_name: &str) -> AgentSession {
        let mut sessions = self.sessions.lock().unwrap();
        let entry = sessions
            .entry(session_id.to_string())
            .or_insert_with(|| AgentSession {
                session_id: session_id.to_string(),
                client_name: client_name.to_string(),
                bound_space_id: None,
                active_tab_id: None,
                leased_tabs: Vec::new(),
                last_seen_at: Utc::now(),
            });
        entry.last_seen_at = Utc::now();
        entry.clone()
    }

    pub fn bind_space(&self, session_id: &str, space_id: Uuid) {
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(session_id) {
            s.bound_space_id = Some(space_id);
            s.last_seen_at = Utc::now();
        }
    }

    pub fn acquire_tab_lease(
        &self,
        session_id: &str,
        tab_id: Uuid,
        takeover: bool,
    ) -> Result<(), AgentError> {
        let mut owners = self.tab_owners.lock().unwrap();
        if let Some(existing) = owners.get(&tab_id) {
            if existing != session_id && !takeover {
                return Err(AgentError::new(
                    AgentErrorCode::TabLocked,
                    format!("Tab {tab_id} is currently leased by session '{existing}'. Pass --takeover to claim it."),
                ));
            }
        }
        owners.insert(tab_id, session_id.to_string());
        drop(owners);

        let mut sessions = self.sessions.lock().unwrap();
        if let Some(s) = sessions.get_mut(session_id) {
            if !s.leased_tabs.contains(&tab_id) {
                s.leased_tabs.push(tab_id);
            }
            s.active_tab_id = Some(tab_id);
            s.last_seen_at = Utc::now();
        }
        Ok(())
    }

    pub fn close_session(&self, session_id: &str) -> Vec<Uuid> {
        let removed = self.sessions.lock().unwrap().remove(session_id);
        let tabs = removed.map(|s| s.leased_tabs).unwrap_or_default();
        let mut owners = self.tab_owners.lock().unwrap();
        for t in &tabs {
            if owners.get(t).map(|o| o == session_id).unwrap_or(false) {
                owners.remove(t);
            }
        }
        tabs
    }

    /// Hot-delete cleanup: unbinds all sessions pointing at `space_id` and revokes their leased tabs.
    pub fn on_space_deleted(&self, space_id: Uuid) -> usize {
        let mut revoked_tabs = Vec::new();
        {
            let mut sessions = self.sessions.lock().unwrap();
            for s in sessions.values_mut() {
                if s.bound_space_id == Some(space_id) {
                    s.bound_space_id = None;
                    s.active_tab_id = None;
                    revoked_tabs.extend(s.leased_tabs.drain(..));
                }
            }
        }
        let mut owners = self.tab_owners.lock().unwrap();
        for t in &revoked_tabs {
            owners.remove(t);
        }
        revoked_tabs.len()
    }
}

/// Computes compact incremental snapshot diffs between consecutive semantic trees.
pub fn diff_snapshots(previous: &str, current: &str) -> Value {
    let prev_lines: Vec<&str> = previous.lines().collect();
    let curr_lines: Vec<&str> = current.lines().collect();
    let added: Vec<&str> = curr_lines
        .iter()
        .filter(|l| !prev_lines.contains(l))
        .copied()
        .collect();
    let removed: Vec<&str> = prev_lines
        .iter()
        .filter(|l| !curr_lines.contains(l))
        .copied()
        .collect();
    json!({
        "changed": !added.is_empty() || !removed.is_empty(),
        "added": added,
        "removed": removed,
    })
}

/// Validates incoming NDJSON request envelope against protocol v2.2/v3.0 contract.
pub fn validate_request_protocol(req: &Value) -> Result<(), AgentError> {
    let proto = req
        .get("protocol_version")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    if proto < AGENT_MIN_PROTOCOL_VERSION {
        return Err(AgentError {
            code: AgentErrorCode::CliOutdated,
            message: format!(
                "lino-agent CLI is outdated (requires v2.2+/v{AGENT_CLI_VERSION}, protocol >= {AGENT_MIN_PROTOCOL_VERSION}). Run `lino-agent.exe setup`."
            ),
            required_version: Some(AGENT_CLI_VERSION.into()),
            update_command: Some("lino-agent.exe setup".into()),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_tab_lease_enforces_lock_and_takeover() {
        let store = AgentSessionStore::new();
        let tab = Uuid::new_v4();
        store.touch_session("s_a", "Claude");
        store.touch_session("s_b", "Codex");

        assert!(store.acquire_tab_lease("s_a", tab, false).is_ok());
        let err = store.acquire_tab_lease("s_b", tab, false).unwrap_err();
        assert_eq!(err.code, AgentErrorCode::TabLocked);

        assert!(store.acquire_tab_lease("s_b", tab, true).is_ok());
    }

    #[test]
    fn path_policy_allows_temp_and_blocks_outside() {
        let ok_file = std::env::temp_dir().join("lino-agent-test-shot.png");
        assert!(AgentFilePathPolicy::validate_path(&ok_file).is_ok());

        #[cfg(windows)]
        let forbidden = PathBuf::from(r"C:\Windows\System32\drivers\etc\hosts");
        #[cfg(not(windows))]
        let forbidden = PathBuf::from("/etc/hosts");

        let err = AgentFilePathPolicy::validate_path(&forbidden).unwrap_err();
        assert_eq!(err.code, AgentErrorCode::Unauthorized);
    }

    #[test]
    fn rejects_outdated_cli_protocol() {
        let old = json!({ "protocol_version": 1, "op": "snapshot" });
        let err = validate_request_protocol(&old).unwrap_err();
        assert_eq!(err.code, AgentErrorCode::CliOutdated);

        let cur = json!({ "protocol_version": 2, "op": "snapshot" });
        assert!(validate_request_protocol(&cur).is_ok());
    }
}
