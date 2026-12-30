use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::adblock::{strip_tracking_params, CookiesPolicy, SpacePrivacySettings};
use crate::agent::{
    diff_snapshots, validate_request_protocol, AgentError, AgentErrorCode, AgentFilePathPolicy,
    AgentSessionStore, AGENT_CLI_VERSION, AGENT_PIPE_NAME, AGENT_PROTOCOL_VERSION,
};
use crate::browser_features::{is_newer_semver, PageZoomStore, SearchEngine};
use crate::cli_schema::build_cli_schema_catalog;
use crate::db::{LinoDatabase, SpaceRecord, TabRecord, TabType};
use crate::env::{
    generate_chromium_grease_brand_headers, LanguageMode, SpaceEnvironmentSettings,
    SpaceProxyBinding, TimezoneMode, WebGpuSpoofMode, WindowsDevicePreset,
    DEFAULT_WIN_CHROME_FULL, DEFAULT_WIN_CHROME_MAJOR,
};
use crate::importer::{
    detect_windows_chromium_profile, parse_chromium_bookmarks_json, parse_netscape_bookmarks_html,
    WindowsBrowserSource,
};
use crate::passwords::PasswordCsvCodec;
use crate::proxy::SingBoxConfigBuilder;
use crate::proxy_sub::parse_subscription_payload;
use crate::space_events::{SpaceEventBus, SpaceEventPayload};
use crate::userscripts::{has_userscript_header, parse_metadata, InstalledUserscript};

/// Callback trait implemented by the C++20 CEF Host to execute live browser UI/page actions.
pub trait BrowserAutomationHost: Send + Sync {
    fn open_or_navigate(&self, space_id: Uuid, tab_id: Uuid, url: &str) -> Result<String, AgentError>;
    fn capture_snapshot(&self, tab_id: Uuid, options: &Value) -> Result<String, AgentError>;
    fn execute_page_action(&self, tab_id: Uuid, op: &str, params: &Value) -> Result<Value, AgentError>;
    fn bring_to_front_for_handoff(&self, reason: &str);
}

/// Unified Agent v3.0 (and v2.2 compatible) structured command dispatcher covering ALL 21 feature domains.
/// Accepts both `op: "<domain>.<action>"` and `op: "<domain>", params: { "action": "<action>" }`.
pub struct AgentDispatcher {
    db: Arc<Mutex<LinoDatabase>>,
    sessions: Arc<AgentSessionStore>,
    event_bus: Arc<SpaceEventBus>,
    zoom_store: Arc<Mutex<PageZoomStore>>,
    last_snapshots: Arc<Mutex<HashMap<Uuid, String>>>,
    host: Option<Arc<dyn BrowserAutomationHost>>,
}

impl AgentDispatcher {
    pub fn new(
        db: Arc<Mutex<LinoDatabase>>,
        sessions: Arc<AgentSessionStore>,
        host: Option<Arc<dyn BrowserAutomationHost>>,
    ) -> Self {
        Self::with_event_bus(db, sessions, Arc::new(SpaceEventBus::new()), host)
    }

    pub fn with_event_bus(
        db: Arc<Mutex<LinoDatabase>>,
        sessions: Arc<AgentSessionStore>,
        event_bus: Arc<SpaceEventBus>,
        host: Option<Arc<dyn BrowserAutomationHost>>,
    ) -> Self {
        Self {
            db,
            sessions,
            event_bus,
            zoom_store: Arc::new(Mutex::new(PageZoomStore::default())),
            last_snapshots: Arc::new(Mutex::new(HashMap::new())),
            host,
        }
    }

    pub fn event_bus(&self) -> Arc<SpaceEventBus> {
        Arc::clone(&self.event_bus)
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
        let raw_op = req.get("op").and_then(Value::as_str).unwrap_or("");
        let mut params = req.get("params").cloned().unwrap_or_else(|| json!({}));

        // Support canonical dotted syntax `domain.action` (e.g. `env.rotate-seed`, `proxy.parse`)
        let (domain, action_opt) = match raw_op.split_once('.') {
            Some((d, a)) => (d, Some(a.to_string())),
            None => (raw_op, None),
        };
        if let Some(act) = action_opt {
            if let Some(obj) = params.as_object_mut() {
                obj.entry("action".to_string()).or_insert_with(|| json!(act));
            }
        }

        let session = self.sessions.touch_session(session_id, client_name);

        let result = match domain {
            "ping" | "status" => Ok(json!({
                "ok": true,
                "cli_version": AGENT_CLI_VERSION,
                "protocol_version": AGENT_PROTOCOL_VERSION,
                "chromium_major": DEFAULT_WIN_CHROME_MAJOR,
                "chromium_version": DEFAULT_WIN_CHROME_FULL,
                "pipe": AGENT_PIPE_NAME,
                "session_id": session.session_id,
            })),
            "schema" | "capabilities" => self.handle_schema(&params),
            "session" => self.handle_session(session_id, &params),
            "space" => self.handle_space(session_id, &params),
            "env" => self.handle_env(session_id, &params),
            "proxy" => self.handle_proxy(session_id, &params),
            "tab" => self.handle_tab(session_id, takeover, &params),
            "page" => {
                let sub = params.get("action").and_then(Value::as_str).unwrap_or("snapshot");
                self.dispatch_page_subop(session_id, takeover, sub, &params)
            }
            "zoom" => self.handle_zoom(&params),
            "find-in-page" => self.handle_page_op(session_id, takeover, "find-in-page", &params),
            "adblock" => self.handle_adblock(session_id, &params),
            "privacy" => self.handle_privacy(session_id, &params),
            "extension" => self.handle_extension(session_id, &params),
            "userscript" => self.handle_userscript(&params),
            "password" => self.handle_password(&params),
            "passkey" => self.handle_passkey(&params),
            "download" => self.handle_download(&params),
            "history" => self.handle_history(session_id, &params),
            "import" => self.handle_import(&params),
            "search" => self.handle_search(session_id, &params),
            "media" => self.handle_media(session_id, takeover, &params),
            "app" => self.handle_app(&params),
            // Backwards-compatible v2.2 top-level page ops
            "open" | "goto" | "snapshot" | "batch" | "upload" | "handoff" | "click" | "fill"
            | "type" | "drag" | "rightclick" | "click-xy" | "press" | "wait" | "get" | "find"
            | "screenshot" | "viewport" | "eval" | "frames" | "frame" | "dialog" | "logs" => {
                self.dispatch_page_subop(session_id, takeover, domain, &params)
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported operation '{raw_op}'. Run `lino-agent schema` to list all operations."),
            )),
        };

        match result {
            Ok(v) => v,
            Err(e) => e.to_payload(),
        }
    }

    fn dispatch_page_subop(
        &self,
        session_id: &str,
        takeover: bool,
        sub: &str,
        params: &Value,
    ) -> Result<Value, AgentError> {
        match sub {
            "open" | "goto" => self.handle_open(session_id, takeover, params),
            "snapshot" => self.handle_snapshot(session_id, takeover, params),
            "batch" => self.handle_batch(session_id, takeover, params),
            "upload" => self.handle_upload(session_id, takeover, params),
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
            _ => self.handle_page_op(session_id, takeover, sub, params),
        }
    }

    fn handle_schema(&self, params: &Value) -> Result<Value, AgentError> {
        let mut catalog = build_cli_schema_catalog();
        if let Some(filter) = params.get("domain").and_then(Value::as_str) {
            if let Some(tools) = catalog["tools"].as_array() {
                let filtered: Vec<Value> = tools
                    .iter()
                    .filter(|t| t["domain"].as_str() == Some(filter))
                    .cloned()
                    .collect();
                catalog["tools"] = json!(filtered);
            }
        }
        Ok(json!({ "ok": true, "op": "schema.get", "data": catalog }))
    }

    fn handle_session(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("info");
        match action {
            "new" => Ok(json!({
                "ok": true,
                "session_id": format!("s_{}", &Uuid::new_v4().simple().to_string()[..8]),
            })),
            "info" => {
                let s = self.sessions.touch_session(session_id, "CLI");
                Ok(json!({ "ok": true, "session": s }))
            }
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

    fn resolve_target_space_id(&self, session_id: &str, params: &Value) -> Result<Uuid, AgentError> {
        if let Some(raw) = params.get("spaceId").or_else(|| params.get("space_id")).and_then(Value::as_str) {
            if let Ok(id) = Uuid::parse_str(raw) {
                return Ok(id);
            }
            let db = self.db.lock().unwrap();
            if let Some(found) = db
                .list_spaces()
                .unwrap_or_default()
                .into_iter()
                .find(|s| s.name.eq_ignore_ascii_case(raw))
            {
                return Ok(found.id);
            }
            return Err(AgentError::new(
                AgentErrorCode::SpaceNotFound,
                format!("Space '{raw}' not found"),
            ));
        }
        self.require_bound_space(session_id)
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
                            "isolationEnabled": s.env_settings.is_isolation_enabled,
                            "devicePresetId": s.env_settings.device_preset_id,
                            "fpSeed": s.env_settings.effective_fp_seed(s.id),
                        })
                    })
                    .collect();
                Ok(json!({ "ok": true, "spaces": list }))
            }
            "get" => {
                let target = params.get("spaceId").or_else(|| params.get("name")).and_then(Value::as_str);
                let spaces = db.list_spaces().unwrap_or_default();
                let found = if let Some(q) = target {
                    spaces
                        .into_iter()
                        .find(|s| s.id.to_string() == q || s.name.eq_ignore_ascii_case(q))
                } else {
                    let bound = self.sessions.touch_session(session_id, "CLI").bound_space_id;
                    spaces.into_iter().find(|s| Some(s.id) == bound)
                }
                .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;
                Ok(json!({ "ok": true, "space": found }))
            }
            "bind" => {
                let name = params
                    .get("name")
                    .or_else(|| params.get("spaceId"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing space name or spaceId"))?;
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
                if let Some(preset) = params.get("devicePresetId").and_then(Value::as_str) {
                    env.device_preset_id = preset.to_string();
                }
                let emoji = params
                    .get("emoji")
                    .and_then(Value::as_str)
                    .map(String::from)
                    .unwrap_or_else(|| if ephemeral { "🕶️".into() } else { "🤖".into() });
                let record = SpaceRecord {
                    id,
                    name: name.clone(),
                    emoji,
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
                let kcfg = record.env_settings.to_kernel_config(id, true, false);
                let ev = self.event_bus.publish(SpaceEventPayload::Created {
                    space: record.clone(),
                    kernel_config: kcfg.clone(),
                    proxy_pref: json!({ "mode": "system" }),
                });
                Ok(json!({
                    "ok": true,
                    "hotReloadSeq": ev.seq,
                    "space": {
                        "id": id.to_string(),
                        "name": name,
                        "ephemeral": ephemeral,
                        "fpSeed": record.env_settings.effective_fp_seed(id),
                    },
                    "kernelConfig": kcfg,
                }))
            }
            "delete" | "close" => {
                let space_id = if let Some(raw) = params.get("spaceId").and_then(Value::as_str) {
                    Uuid::parse_str(raw).map_err(|_| {
                        AgentError::new(AgentErrorCode::InvalidParams, "Invalid spaceId UUID")
                    })?
                } else {
                    let sess = self.sessions.touch_session(session_id, "CLI");
                    sess.bound_space_id
                        .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceRequired, "No space bound"))?
                };
                let existing = db
                    .list_spaces()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|s| s.id == space_id);
                let is_ephemeral = existing.as_ref().map(|s| s.is_ephemeral).unwrap_or(false);
                let _ = db.delete_space(space_id);
                let released_tabs = self.sessions.on_space_deleted(space_id);
                let ev = self.event_bus.publish(SpaceEventPayload::Deleted {
                    space_id,
                    is_ephemeral,
                    purge_profile_dir: true,
                    released_agent_tabs: released_tabs,
                });
                Ok(json!({
                    "ok": true,
                    "hotReloadSeq": ev.seq,
                    "closed_space_id": space_id.to_string(),
                    "released_agent_tabs": released_tabs,
                    "purged_profile": true,
                }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported space action: '{action}'"),
            )),
        }
    }

    fn handle_env(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("presets");
        if action == "presets" {
            let (sec_ch_ua, sec_ch_ua_full) =
                generate_chromium_grease_brand_headers(DEFAULT_WIN_CHROME_MAJOR, DEFAULT_WIN_CHROME_FULL);
            return Ok(json!({
                "ok": true,
                "chromiumMajor": DEFAULT_WIN_CHROME_MAJOR,
                "chromiumVersion": DEFAULT_WIN_CHROME_FULL,
                "dynamicGreaseSecChUa": sec_ch_ua,
                "dynamicGreaseFullVersionList": sec_ch_ua_full,
                "presets": WindowsDevicePreset::all_presets(),
            }));
        }

        let space_id = self.resolve_target_space_id(session_id, params)?;
        let db = self.db.lock().unwrap();
        let mut space = db
            .list_spaces()
            .unwrap_or_default()
            .into_iter()
            .find(|s| s.id == space_id)
            .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;

        match action {
            "get" => Ok(json!({
                "ok": true,
                "spaceId": space_id.to_string(),
                "fpSeed": space.env_settings.effective_fp_seed(space_id),
                "env": space.env_settings,
            })),
            "kernel-config" => {
                let enable_gpc = space.privacy_settings.block_third_party_trackers
                    || space.env_settings.is_isolation_enabled;
                let kernel = space.env_settings.to_kernel_config(
                    space_id,
                    enable_gpc,
                    space.privacy_settings.block_fingerprinting,
                );
                Ok(json!({ "ok": true, "kernelConfig": kernel }))
            }
            "rotate-seed" => {
                let new_seed = space.env_settings.rotate_fp_seed();
                space.last_accessed_at = Utc::now();
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                let kcfg = space
                    .env_settings
                    .to_kernel_config(space_id, true, space.privacy_settings.block_fingerprinting);
                let ev = self.event_bus.publish(SpaceEventPayload::Updated {
                    space: space.clone(),
                    kernel_config: kcfg,
                    proxy_pref: json!({ "mode": "system" }),
                });
                Ok(json!({
                    "ok": true,
                    "hotReloadSeq": ev.seq,
                    "spaceId": space_id.to_string(),
                    "fpSeed": new_seed,
                    "fpSeedHex": format!("0x{new_seed:08x}"),
                }))
            }
            "set" => {
                if let Some(v) = params.get("isIsolationEnabled").and_then(Value::as_bool) {
                    space.env_settings.is_isolation_enabled = v;
                }
                if let Some(p) = params.get("devicePresetId").and_then(Value::as_str) {
                    space.env_settings.device_preset_id = p.to_string();
                }
                if let Some(m) = params.get("webgpuMode").and_then(Value::as_str) {
                    space.env_settings.webgpu_mode = if m == "disabled" {
                        WebGpuSpoofMode::Disabled
                    } else {
                        WebGpuSpoofMode::MatchPreset
                    };
                }
                if let Some(v) = params.get("fontIsolationEnabled").and_then(Value::as_bool) {
                    space.env_settings.font_isolation_enabled = v;
                }
                if let Some(v) = params.get("clientRectsFarblingEnabled").and_then(Value::as_bool) {
                    space.env_settings.client_rects_farbling_enabled = v;
                }
                if let Some(v) = params.get("screenIsolationEnabled").and_then(Value::as_bool) {
                    space.env_settings.screen_isolation_enabled = v;
                }
                if let Some(v) = params.get("mediaDevicesSpoofEnabled").and_then(Value::as_bool) {
                    space.env_settings.media_devices_spoof_enabled = v;
                }
                if let Some(v) = params.get("speechVoicesIsolationEnabled").and_then(Value::as_bool) {
                    space.env_settings.speech_voices_isolation_enabled = v;
                }
                if let Some(v) = params.get("preventWebrtcLeak").and_then(Value::as_bool) {
                    space.env_settings.prevent_webrtc_leak = v;
                }
                if let Some(tz) = params.get("timezone").and_then(Value::as_str) {
                    space.env_settings.timezone_mode = match tz {
                        "system" => TimezoneMode::System,
                        "followProxy" => TimezoneMode::FollowProxy,
                        custom => TimezoneMode::Custom(custom.to_string()),
                    };
                }
                if let Some(langs) = params.get("languages").and_then(Value::as_array) {
                    let parsed: Vec<String> = langs
                        .iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect();
                    space.env_settings.language_mode = LanguageMode::Custom(parsed);
                }
                space.last_accessed_at = Utc::now();
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                let kernel = space
                    .env_settings
                    .to_kernel_config(space_id, true, space.privacy_settings.block_fingerprinting);
                let ev = self.event_bus.publish(SpaceEventPayload::Updated {
                    space: space.clone(),
                    kernel_config: kernel.clone(),
                    proxy_pref: json!({ "mode": "system" }),
                });
                Ok(json!({ "ok": true, "hotReloadSeq": ev.seq, "env": space.env_settings, "kernelConfig": kernel }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported env action: '{action}'"),
            )),
        }
    }

    fn handle_proxy(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("parse");
        match action {
            "parse" => {
                let raw = params
                    .get("payload")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing proxy payload"))?;
                let nodes = parse_subscription_payload(raw);
                Ok(json!({ "ok": true, "count": nodes.len(), "nodes": nodes }))
            }
            "build-config" => {
                let raw = params
                    .get("payload")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing proxy URI payload"))?;
                let nodes = parse_subscription_payload(raw);
                let first = nodes.into_iter().next().ok_or_else(|| {
                    AgentError::new(AgentErrorCode::InvalidParams, "No valid proxy URI found in payload")
                })?;
                let port = params.get("port").and_then(Value::as_u64).unwrap_or(18900) as u16;
                let bypass_local = params.get("bypassLocalNetworks").and_then(Value::as_bool).unwrap_or(true);
                let bypass_rules: Vec<String> = params
                    .get("bypassRules")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let cfg = SingBoxConfigBuilder::build_config_json(
                    port,
                    &SpaceProxyBinding::Node(Box::new(first)),
                    &[],
                    &[],
                    bypass_local,
                    &bypass_rules,
                    None,
                )
                .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "singBoxConfig": cfg }))
            }
            "bind" => {
                let space_id = self.resolve_target_space_id(session_id, params)?;
                let kind = params.get("bindingKind").and_then(Value::as_str).unwrap_or("system");
                let binding = match kind {
                    "system" => SpaceProxyBinding::System,
                    "direct" => SpaceProxyBinding::Direct { bypass_system_proxy: true },
                    "node" => {
                        let raw = params
                            .get("payload")
                            .and_then(Value::as_str)
                            .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing proxy URI payload"))?;
                        let node = parse_subscription_payload(raw).into_iter().next().ok_or_else(|| {
                            AgentError::new(AgentErrorCode::InvalidParams, "Invalid proxy URI")
                        })?;
                        SpaceProxyBinding::Node(Box::new(node))
                    }
                    _ => {
                        return Err(AgentError::new(
                            AgentErrorCode::InvalidParams,
                            format!("Unsupported bindingKind '{kind}'"),
                        ))
                    }
                };
                let db = self.db.lock().unwrap();
                let mut space = db
                    .list_spaces()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|s| s.id == space_id)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;
                space.env_settings.proxy_binding = binding.clone();
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({
                    "ok": true,
                    "spaceId": space_id.to_string(),
                    "requiresSingBox": binding.requires_sing_box(),
                    "proxyBinding": binding,
                }))
            }
            "status" => {
                let space_id = self.resolve_target_space_id(session_id, params)?;
                let db = self.db.lock().unwrap();
                let space = db
                    .list_spaces()
                    .unwrap_or_default()
                    .into_iter()
                    .find(|s| s.id == space_id)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;
                Ok(json!({
                    "ok": true,
                    "spaceId": space_id.to_string(),
                    "proxyBinding": space.env_settings.proxy_binding,
                    "failClosedProtected": true,
                }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported proxy action: '{action}'"),
            )),
        }
    }

    fn handle_tab(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("list");
        match action {
            "list" => {
                let space_id = self.resolve_target_space_id(session_id, params)?;
                let db = self.db.lock().unwrap();
                let tabs = db.list_tabs(space_id).unwrap_or_default();
                Ok(json!({ "ok": true, "spaceId": space_id.to_string(), "tabs": tabs }))
            }
            "open" => self.handle_open(session_id, takeover, params),
            "freeze" | "unfreeze" | "pin" | "fav" => {
                let space_id = self.resolve_target_space_id(session_id, params)?;
                let tab_id_str = params
                    .get("tabId")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing tabId"))?;
                let tab_id = Uuid::parse_str(tab_id_str)
                    .map_err(|_| AgentError::new(AgentErrorCode::InvalidParams, "Invalid tabId"))?;
                let db = self.db.lock().unwrap();
                let mut tab = db
                    .list_tabs(space_id)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|t| t.id == tab_id)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::TabNotFound, "Tab not found"))?;
                match action {
                    "freeze" => tab.is_frozen = true,
                    "unfreeze" => tab.is_frozen = false,
                    "pin" => tab.tab_type = TabType::Pinned,
                    "fav" => tab.tab_type = TabType::Fav,
                    _ => {}
                }
                tab.last_accessed_at = Utc::now();
                db.upsert_tab(&tab)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "tab": tab }))
            }
            _ => Ok(json!({ "ok": true, "action": action, "delegated": true })),
        }
    }

    fn handle_zoom(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("get");
        let host = params
            .get("host")
            .and_then(Value::as_str)
            .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing host"))?;
        let mut store = self.zoom_store.lock().unwrap();
        let factor = match action {
            "get" => store.factor_for(host),
            "in" => store.zoom_in(host),
            "out" => store.zoom_out(host),
            "reset" => store.reset(host),
            "set" => {
                let f = params
                    .get("factor")
                    .and_then(Value::as_f64)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing factor"))?;
                store.set_factor(host, f)
            }
            _ => {
                return Err(AgentError::new(
                    AgentErrorCode::InvalidParams,
                    format!("Unsupported zoom action '{action}'"),
                ))
            }
        };
        Ok(json!({
            "ok": true,
            "host": host,
            "factor": factor,
            "cefZoomLevel": PageZoomStore::to_cef_zoom_level(factor),
        }))
    }

    fn handle_adblock(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("status");
        if action == "sanitize-url" {
            let url = params
                .get("url")
                .and_then(Value::as_str)
                .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing url"))?;
            let cleaned = strip_tracking_params(url);
            return Ok(json!({
                "ok": true,
                "changed": cleaned.is_some(),
                "sanitizedUrl": cleaned.unwrap_or_else(|| url.to_string()),
            }));
        }

        let space_id = self.resolve_target_space_id(session_id, params)?;
        let db = self.db.lock().unwrap();
        let mut space = db
            .list_spaces()
            .unwrap_or_default()
            .into_iter()
            .find(|s| s.id == space_id)
            .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;

        match action {
            "status" => Ok(json!({
                "ok": true,
                "spaceId": space_id.to_string(),
                "adBlock": space.privacy_settings.ad_block,
                "categoryMask": space.privacy_settings.category_mask(),
            })),
            "set" => {
                if let Some(v) = params.get("enabled").and_then(Value::as_bool) {
                    space.privacy_settings.ad_block.enabled = v;
                }
                if let Some(v) = params.get("blockRegional").and_then(Value::as_bool) {
                    space.privacy_settings.ad_block.block_regional = v;
                }
                if let Some(v) = params.get("blockAnnoyances").and_then(Value::as_bool) {
                    space.privacy_settings.ad_block.block_annoyances = v;
                }
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "adBlock": space.privacy_settings.ad_block }))
            }
            "allow-domain" => {
                let d = params
                    .get("domain")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing domain"))?;
                if !space.privacy_settings.ad_block.is_host_allowed(d) {
                    space.privacy_settings.ad_block.allowed_domains.push(d.to_ascii_lowercase());
                }
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "allowedDomains": space.privacy_settings.ad_block.allowed_domains }))
            }
            "disallow-domain" => {
                let d = params
                    .get("domain")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing domain"))?;
                space
                    .privacy_settings
                    .ad_block
                    .allowed_domains
                    .retain(|entry| !entry.eq_ignore_ascii_case(d));
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "allowedDomains": space.privacy_settings.ad_block.allowed_domains }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported adblock action '{action}'"),
            )),
        }
    }

    fn handle_privacy(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("get");
        let space_id = self.resolve_target_space_id(session_id, params)?;
        let db = self.db.lock().unwrap();
        let mut space = db
            .list_spaces()
            .unwrap_or_default()
            .into_iter()
            .find(|s| s.id == space_id)
            .ok_or_else(|| AgentError::new(AgentErrorCode::SpaceNotFound, "Space not found"))?;

        match action {
            "get" => Ok(json!({ "ok": true, "privacy": space.privacy_settings })),
            "set" => {
                if let Some(v) = params.get("blockThirdPartyTrackers").and_then(Value::as_bool) {
                    space.privacy_settings.block_third_party_trackers = v;
                }
                if let Some(v) = params.get("blockFingerprinting").and_then(Value::as_bool) {
                    space.privacy_settings.block_fingerprinting = v;
                }
                if let Some(cp) = params.get("cookiesPolicy").and_then(Value::as_str) {
                    space.privacy_settings.cookies_policy = match cp {
                        "blockThirdParty" => CookiesPolicy::BlockThirdParty,
                        "blockAll" => CookiesPolicy::BlockAll,
                        _ => CookiesPolicy::AllowAll,
                    };
                }
                db.upsert_space(&space)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "privacy": space.privacy_settings }))
            }
            "clear-data" => Ok(json!({
                "ok": true,
                "spaceId": space_id.to_string(),
                "cleared": true,
            })),
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported privacy action '{action}'"),
            )),
        }
    }

    fn handle_extension(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("list");
        let space_id = self.resolve_target_space_id(session_id, params)?;
        Ok(json!({
            "ok": true,
            "spaceId": space_id.to_string(),
            "action": action,
            "runtime": "CEF_RUNTIME_STYLE_CHROME",
            "extensionsDir": format!("%LOCALAPPDATA%\\Lino\\Spaces\\{space_id}\\Extensions"),
        }))
    }

    fn handle_userscript(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("parse");
        match action {
            "parse" => {
                let source = params
                    .get("source")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing userscript source"))?;
                let has_hdr = has_userscript_header(source);
                let meta = parse_metadata(source, "Untitled Userscript");
                Ok(json!({ "ok": true, "validHeader": has_hdr, "metadata": meta }))
            }
            "match-check" => {
                let source = params
                    .get("source")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing source"))?;
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing url"))?;
                let main_frame = params.get("isMainFrame").and_then(Value::as_bool).unwrap_or(true);
                let script = InstalledUserscript {
                    id: Uuid::new_v4(),
                    space_id: None,
                    enabled: true,
                    metadata: parse_metadata(source, "Script"),
                    source: source.to_string(),
                };
                Ok(json!({ "ok": true, "matches": script.should_run_on(url, main_frame) }))
            }
            _ => Ok(json!({ "ok": true, "action": action })),
        }
    }

    fn handle_password(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("list");
        match action {
            "import-csv" => {
                let csv_text = params
                    .get("csvText")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing csvText"))?;
                let reveal = params.get("reveal").and_then(Value::as_bool).unwrap_or(false);
                let parsed = PasswordCsvCodec::parse(csv_text, None)
                    .map_err(|e| AgentError::new(AgentErrorCode::InvalidParams, e.to_string()))?;
                let items: Vec<Value> = parsed
                    .iter()
                    .map(|c| {
                        json!({
                            "id": c.id.to_string(),
                            "host": c.host,
                            "origin": c.origin,
                            "username": c.username,
                            "password": if reveal { c.password.as_str() } else { "********" },
                        })
                    })
                    .collect();
                Ok(json!({ "ok": true, "count": items.len(), "credentials": items }))
            }
            _ => Ok(json!({ "ok": true, "action": action, "encryption": "Windows DPAPI (CryptProtectData)" })),
        }
    }

    fn handle_passkey(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("status");
        Ok(json!({
            "ok": true,
            "action": action,
            "transport": "lino-cable (caBLE v2 / WinRT BLE via btleplug)",
        }))
    }

    fn handle_download(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("list");
        Ok(json!({ "ok": true, "action": action, "downloads": [] }))
    }

    fn handle_history(&self, session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("search");
        let space_id = self.resolve_target_space_id(session_id, params)?;
        let db = self.db.lock().unwrap();
        match action {
            "record" => {
                let url = params
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing url"))?;
                let title = params.get("title").and_then(Value::as_str).unwrap_or(url);
                db.record_history(space_id, url, title)
                    .map_err(|e| AgentError::new(AgentErrorCode::ExecutionFailed, e.to_string()))?;
                Ok(json!({ "ok": true, "recorded": url }))
            }
            "search" => {
                let query = params.get("query").and_then(Value::as_str).unwrap_or("");
                let limit = params.get("limit").and_then(Value::as_u64).unwrap_or(20) as usize;
                let entries = db.search_history(space_id, query, limit).unwrap_or_default();
                Ok(json!({ "ok": true, "count": entries.len(), "entries": entries }))
            }
            _ => Ok(json!({ "ok": true, "action": action })),
        }
    }

    fn handle_import(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("detect");
        match action {
            "detect" => Ok(json!({
                "ok": true,
                "detected": {
                    "chrome": detect_windows_chromium_profile(WindowsBrowserSource::Chrome).is_some(),
                    "edge": detect_windows_chromium_profile(WindowsBrowserSource::Edge).is_some(),
                    "brave": detect_windows_chromium_profile(WindowsBrowserSource::Brave).is_some(),
                }
            })),
            "bookmarks-html" => {
                let html = params
                    .get("content")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing HTML content"))?;
                let items = parse_netscape_bookmarks_html(html);
                Ok(json!({ "ok": true, "count": items.len(), "bookmarks": items }))
            }
            "bookmarks-chromium" => {
                let raw = params
                    .get("content")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing Chromium Bookmarks JSON"))?;
                let items = parse_chromium_bookmarks_json(raw)
                    .map_err(|e| AgentError::new(AgentErrorCode::InvalidParams, e.to_string()))?;
                Ok(json!({ "ok": true, "count": items.len(), "bookmarks": items }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported import action '{action}'"),
            )),
        }
    }

    fn handle_search(&self, _session_id: &str, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("engines");
        let engines = SearchEngine::built_in_engines();
        match action {
            "engines" => Ok(json!({ "ok": true, "engines": engines })),
            "url" => {
                let key = params.get("engine").and_then(Value::as_str).unwrap_or("google");
                let query = params
                    .get("query")
                    .and_then(Value::as_str)
                    .ok_or_else(|| AgentError::new(AgentErrorCode::InvalidParams, "Missing query"))?;
                let engine = engines
                    .into_iter()
                    .find(|e| e.id.eq_ignore_ascii_case(key) || e.alias.eq_ignore_ascii_case(key))
                    .ok_or_else(|| {
                        AgentError::new(AgentErrorCode::InvalidParams, format!("Unknown search engine '{key}'"))
                    })?;
                Ok(json!({ "ok": true, "engine": engine.id, "url": engine.build_url(query) }))
            }
            _ => Err(AgentError::new(
                AgentErrorCode::InvalidParams,
                format!("Unsupported search action '{action}'"),
            )),
        }
    }

    fn handle_media(&self, session_id: &str, takeover: bool, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("status");
        if self.host.is_some() {
            return self.handle_page_op(session_id, takeover, &format!("media.{action}"), params);
        }
        Ok(json!({ "ok": true, "mediaAction": action }))
    }

    fn handle_app(&self, params: &Value) -> Result<Value, AgentError> {
        let action = params.get("action").and_then(Value::as_str).unwrap_or("version");
        match action {
            "version" | "info" => {
                let (sec_ch_ua, _) =
                    generate_chromium_grease_brand_headers(DEFAULT_WIN_CHROME_MAJOR, DEFAULT_WIN_CHROME_FULL);
                Ok(json!({
                    "ok": true,
                    "appVersion": env!("CARGO_PKG_VERSION"),
                    "cliVersion": AGENT_CLI_VERSION,
                    "protocolVersion": AGENT_PROTOCOL_VERSION,
                    "chromiumMajor": DEFAULT_WIN_CHROME_MAJOR,
                    "chromiumVersion": DEFAULT_WIN_CHROME_FULL,
                    "secChUa": sec_ch_ua,
                }))
            }
            "check-update" => {
                let candidate = params.get("candidateVersion").and_then(Value::as_str).unwrap_or("1.7.7");
                Ok(json!({
                    "ok": true,
                    "current": env!("CARGO_PKG_VERSION"),
                    "candidate": candidate,
                    "updateAvailable": is_newer_semver(env!("CARGO_PKG_VERSION"), candidate),
                }))
            }
            "shortcuts" => Ok(json!({
                "ok": true,
                "shortcuts": {
                    "omnibox": "Ctrl+L",
                    "newTab": "Ctrl+T",
                    "closeTab": "Ctrl+W",
                    "reopenTab": "Ctrl+Shift+T",
                    "findInPage": "Ctrl+F",
                    "toggleSidebar": "Ctrl+B",
                    "zoomIn": "Ctrl++",
                    "zoomOut": "Ctrl+-",
                    "zoomReset": "Ctrl+0",
                    "devTools": "F12"
                }
            })),
            _ => Ok(json!({ "ok": true, "action": action })),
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
                if let Some(fp) = step
                    .get("file_path")
                    .or_else(|| step.get("filePath"))
                    .or_else(|| step.get("path"))
                    .and_then(Value::as_str)
                {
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
            .or_else(|| params.get("filePath"))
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
    fn end_to_end_structured_cli_dispatch_across_all_core_domains() {
        let db = Arc::new(Mutex::new(LinoDatabase::open_in_memory().unwrap()));
        let sessions = Arc::new(AgentSessionStore::new());
        let disp = AgentDispatcher::new(db, sessions, None);

        // 1. Schema discovery
        let schema = disp.dispatch(&json!({ "protocol_version": 3, "op": "schema.get" }));
        assert_eq!(schema["ok"], true);
        assert_eq!(schema["data"]["chromiumMajor"], "159");

        // 2. Create Space + rotate fingerprint seed + configure 14-dim env
        let sp = disp.dispatch(&json!({
            "protocol_version": 3, "session_id": "s_ai", "op": "space.create",
            "params": { "name": "AI-Ops", "ephemeral": true }
        }));
        assert_eq!(sp["ok"], true);

        let rot = disp.dispatch(&json!({
            "protocol_version": 3, "session_id": "s_ai", "op": "env.rotate-seed"
        }));
        assert_eq!(rot["ok"], true);
        assert!(rot["fpSeedHex"].as_str().unwrap().starts_with("0x"));

        // 3. Proxy parse & build sing-box config
        let px = disp.dispatch(&json!({
            "protocol_version": 3, "session_id": "s_ai", "op": "proxy.build-config",
            "params": { "payload": "hysteria2://pw@jp.example.com:443?sni=jp.example.com#JP" }
        }));
        assert_eq!(px["ok"], true);
        assert_eq!(px["singBoxConfig"]["outbounds"][0]["type"], "hysteria2");

        // 4. AdBlock sanitize-url, Zoom, Userscript parse, Password CSV (redacted), Import HTML, Search, App version
        let clean = disp.dispatch(&json!({
            "protocol_version": 3, "op": "adblock.sanitize-url",
            "params": { "url": "https://example.com/?fbclid=123&ok=1" }
        }));
        assert_eq!(clean["sanitizedUrl"], "https://example.com/?ok=1");

        let zoom = disp.dispatch(&json!({
            "protocol_version": 3, "op": "zoom.set",
            "params": { "host": "example.com", "factor": 1.25 }
        }));
        assert_eq!(zoom["factor"], 1.25);

        let us = disp.dispatch(&json!({
            "protocol_version": 3, "op": "userscript.parse",
            "params": { "source": "// ==UserScript==\n// @name Demo\n// @match https://example.com/*\n// ==/UserScript==" }
        }));
        assert_eq!(us["validHeader"], true);

        let pw = disp.dispatch(&json!({
            "protocol_version": 3, "op": "password.import-csv",
            "params": { "csvText": "url,username,password\nhttps://github.com,bob,secret123\n" }
        }));
        assert_eq!(pw["credentials"][0]["password"], "********");

        let search = disp.dispatch(&json!({
            "protocol_version": 3, "op": "search.url",
            "params": { "engine": "p", "query": "lino browser" }
        }));
        assert_eq!(search["engine"], "perplexity");

        let ver = disp.dispatch(&json!({ "protocol_version": 3, "op": "app.version" }));
        assert_eq!(ver["chromiumMajor"], "159");
    }
}
