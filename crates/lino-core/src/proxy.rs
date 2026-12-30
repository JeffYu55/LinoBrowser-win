use std::collections::{HashMap, HashSet};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::env::SpaceProxyBinding;

pub const LOCAL_NETWORK_CIDRS: &[&str] = &[
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "fc00::/7",
    "fe80::/10",
];

/// Port 1 on loopback is intentionally unreachable and enforces Fail-Closed when sing-box fails.
pub const FAIL_CLOSED_PORT: u16 = 1;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum ProxyProtocol {
    Vless,
    Vmess,
    Trojan,
    Shadowsocks,
    Anytls,
    Mieru,
    Hysteria2,
    Tuic,
    Socks5,
    Http,
    CustomSingBoxJSON,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyNode {
    pub id: Uuid,
    pub name: String,
    pub protocol_type: ProxyProtocol,
    pub server: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub uuid: Option<String>,
    pub method: Option<String>,
    pub flow: Option<String>,
    pub network: Option<String>,
    pub tls_enabled: bool,
    pub server_name: Option<String>,
    pub allow_insecure: bool,
    pub alpn: Option<Vec<String>>,
    pub reality_public_key: Option<String>,
    pub reality_short_id: Option<String>,
    pub fingerprint: Option<String>,
    pub ws_path: Option<String>,
    pub ws_host: Option<String>,
    pub grpc_service_name: Option<String>,
    pub up_mbps: Option<u32>,
    pub down_mbps: Option<u32>,
    pub obfs_type: Option<String>,
    pub obfs_password: Option<String>,
    pub raw_outbound_json: Option<String>,
    pub congestion_control: Option<String>,
    pub udp_relay_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SavedProxyProfile {
    pub id: Uuid,
    pub name: String,
    pub chain_node_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParsedBypassRules {
    pub domains: Vec<String>,
    pub domain_suffixes: Vec<String>,
    pub ip_cidrs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppliedProxyState {
    System,
    LocalProxy { port: u16, bypass_list: Vec<String> },
    FailClosed,
}

impl AppliedProxyState {
    /// Returns Chromium `proxy` preference JSON consumed by `CefRequestContext::SetPreference("proxy", ...)`.
    pub fn to_chromium_proxy_pref(&self) -> Value {
        match self {
            Self::System => json!({ "mode": "system" }),
            Self::LocalProxy { port, bypass_list } => json!({
                "mode": "fixed_servers",
                "server": format!("http=127.0.0.1:{port};https=127.0.0.1:{port}"),
                "bypass_list": bypass_list.join(";"),
            }),
            Self::FailClosed => json!({
                "mode": "fixed_servers",
                "server": format!("http=127.0.0.1:{FAIL_CLOSED_PORT};https=127.0.0.1:{FAIL_CLOSED_PORT}"),
                "bypass_list": "",
            }),
        }
    }
}

pub struct SingBoxConfigBuilder;

impl SingBoxConfigBuilder {
    pub fn parse_bypass_rules(raw_rules: &[String]) -> ParsedBypassRules {
        let mut out = ParsedBypassRules::default();
        let mut seen_domains = HashSet::new();
        let mut seen_suffixes = HashSet::new();
        let mut seen_cidrs = HashSet::new();

        for raw in raw_rules {
            let trimmed = raw.trim().to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if trimmed.contains('/') {
                if seen_cidrs.insert(trimmed.clone()) {
                    out.ip_cidrs.push(trimmed);
                }
                continue;
            }
            if let Some(base) = trimmed.strip_prefix("*.") {
                if !base.is_empty() {
                    let suffix = format!(".{base}");
                    if seen_suffixes.insert(suffix.clone()) {
                        out.domain_suffixes.push(suffix);
                    }
                }
                continue;
            }
            if trimmed.starts_with('.') {
                if trimmed.len() > 1 && seen_suffixes.insert(trimmed.clone()) {
                    out.domain_suffixes.push(trimmed);
                }
                continue;
            }
            if seen_domains.insert(trimmed.clone()) {
                out.domains.push(trimmed.clone());
            }
            let suffix = format!(".{trimmed}");
            if seen_suffixes.insert(suffix.clone()) {
                out.domain_suffixes.push(suffix);
            }
        }
        out
    }

    pub fn chromium_bypass_list(bypass_local_networks: bool, bypass_rules: &[String]) -> Vec<String> {
        let mut list = vec![
            "localhost".into(),
            "*.localhost".into(),
            "127.0.0.1".into(),
            "[::1]".into(),
        ];
        if bypass_local_networks {
            list.push("*.local".into());
            list.push("<local>".into());
        }
        let mut seen: HashSet<String> = list.iter().cloned().collect();
        for raw in bypass_rules {
            let trimmed = raw.trim().to_ascii_lowercase();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.contains('/') {
                continue;
            }
            let entry = if trimmed.starts_with('.') {
                format!("*{trimmed}")
            } else {
                trimmed
            };
            if seen.insert(entry.clone()) {
                list.push(entry);
            }
        }
        list
    }

    pub fn build_node_outbound(node: &ProxyNode, tag: &str, detour: Option<&str>) -> Result<Value> {
        let mut obj = match node.protocol_type {
            ProxyProtocol::CustomSingBoxJSON => {
                let raw = node
                    .raw_outbound_json
                    .as_deref()
                    .ok_or_else(|| anyhow!("Custom sing-box node missing rawOutboundJSON"))?;
                let mut parsed: Value =
                    serde_json::from_str(raw).context("Invalid custom sing-box outbound JSON")?;
                let map = parsed
                    .as_object_mut()
                    .ok_or_else(|| anyhow!("Custom outbound JSON must be an object"))?;
                map.insert("tag".into(), json!(tag));
                parsed
            }
            ProxyProtocol::Http => {
                let mut m = json!({
                    "type": "http",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                });
                if let Some(u) = &node.username {
                    m["username"] = json!(u);
                }
                if let Some(p) = &node.password {
                    m["password"] = json!(p);
                }
                if node.tls_enabled {
                    m["tls"] = Self::build_tls(node);
                }
                m
            }
            ProxyProtocol::Socks5 => {
                let mut m = json!({
                    "type": "socks",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                    "version": "5",
                });
                if let Some(u) = &node.username {
                    m["username"] = json!(u);
                }
                if let Some(p) = &node.password {
                    m["password"] = json!(p);
                }
                m
            }
            ProxyProtocol::Shadowsocks => json!({
                "type": "shadowsocks",
                "tag": tag,
                "server": node.server,
                "server_port": node.port,
                "method": node.method.as_deref().unwrap_or("aes-256-gcm"),
                "password": node.password.as_deref().unwrap_or(""),
            }),
            ProxyProtocol::Trojan => {
                let mut m = json!({
                    "type": "trojan",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                    "password": node.password.as_deref().unwrap_or(""),
                    "tls": Self::build_tls(node),
                });
                if let Some(t) = Self::build_transport(node) {
                    m["transport"] = t;
                }
                m
            }
            ProxyProtocol::Vless => {
                let mut m = json!({
                    "type": "vless",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                    "uuid": node.uuid.as_deref().unwrap_or(""),
                });
                if let Some(flow) = &node.flow {
                    if !flow.is_empty() {
                        m["flow"] = json!(flow);
                    }
                }
                if node.tls_enabled || node.reality_public_key.is_some() {
                    m["tls"] = Self::build_tls(node);
                }
                if let Some(t) = Self::build_transport(node) {
                    m["transport"] = t;
                }
                m
            }
            ProxyProtocol::Vmess => {
                let mut m = json!({
                    "type": "vmess",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                    "uuid": node.uuid.as_deref().unwrap_or(""),
                    "security": node.method.as_deref().unwrap_or("auto"),
                });
                if node.tls_enabled {
                    m["tls"] = Self::build_tls(node);
                }
                if let Some(t) = Self::build_transport(node) {
                    m["transport"] = t;
                }
                m
            }
            ProxyProtocol::Hysteria2 => {
                let mut m = json!({
                    "type": "hysteria2",
                    "tag": tag,
                    "server": node.server,
                    "server_port": node.port,
                    "password": node.password.as_deref().unwrap_or(""),
                    "tls": Self::build_tls(node),
                });
                if let Some(up) = node.up_mbps {
                    m["up_mbps"] = json!(up);
                }
                if let Some(down) = node.down_mbps {
                    m["down_mbps"] = json!(down);
                }
                if let Some(obfs) = &node.obfs_type {
                    m["obfs"] = json!({
                        "type": obfs,
                        "password": node.obfs_password.as_deref().unwrap_or(""),
                    });
                }
                m
            }
            ProxyProtocol::Tuic => json!({
                "type": "tuic",
                "tag": tag,
                "server": node.server,
                "server_port": node.port,
                "uuid": node.uuid.as_deref().unwrap_or(""),
                "password": node.password.as_deref().unwrap_or(""),
                "congestion_control": node.congestion_control.as_deref().unwrap_or("bbr"),
                "udp_relay_mode": node.udp_relay_mode.as_deref().unwrap_or("native"),
                "tls": Self::build_tls(node),
            }),
            ProxyProtocol::Anytls => json!({
                "type": "anytls",
                "tag": tag,
                "server": node.server,
                "server_port": node.port,
                "password": node.password.as_deref().unwrap_or(""),
                "tls": Self::build_tls(node),
            }),
            ProxyProtocol::Mieru => json!({
                "type": "mieru",
                "tag": tag,
                "server": node.server,
                "server_port": node.port,
                "username": node.username.as_deref().unwrap_or(""),
                "password": node.password.as_deref().unwrap_or(""),
            }),
        };

        if let Some(d) = detour {
            if let Some(map) = obj.as_object_mut() {
                map.insert("detour".into(), json!(d));
            }
        }
        Ok(obj)
    }

    fn build_tls(node: &ProxyNode) -> Value {
        let mut tls = json!({
            "enabled": true,
            "server_name": node.server_name.as_deref().unwrap_or(&node.server),
            "insecure": node.allow_insecure,
        });
        if let Some(alpn) = &node.alpn {
            if !alpn.is_empty() {
                tls["alpn"] = json!(alpn);
            }
        }
        if let Some(fp) = &node.fingerprint {
            if !fp.is_empty() {
                tls["utls"] = json!({ "enabled": true, "fingerprint": fp });
            }
        }
        if let Some(pk) = &node.reality_public_key {
            if !pk.is_empty() {
                tls["reality"] = json!({
                    "enabled": true,
                    "public_key": pk,
                    "short_id": node.reality_short_id.as_deref().unwrap_or(""),
                });
            }
        }
        tls
    }

    fn build_transport(node: &ProxyNode) -> Option<Value> {
        match node.network.as_deref() {
            Some("ws") => {
                let mut t = json!({
                    "type": "ws",
                    "path": node.ws_path.as_deref().unwrap_or("/"),
                });
                if let Some(h) = &node.ws_host {
                    if !h.is_empty() {
                        t["headers"] = json!({ "Host": h });
                    }
                }
                Some(t)
            }
            Some("grpc") => Some(json!({
                "type": "grpc",
                "service_name": node.grpc_service_name.as_deref().unwrap_or(""),
            })),
            _ => None,
        }
    }

    pub fn build_config_json(
        listen_port: u16,
        binding: &SpaceProxyBinding,
        custom_nodes: &[ProxyNode],
        saved_proxies: &[SavedProxyProfile],
        bypass_local_networks: bool,
        bypass_rules: &[String],
        clash_api_port: Option<u16>,
    ) -> Result<Value> {
        let mut outbounds: Vec<Value> = Vec::new();
        let default_tag: String;

        match binding {
            SpaceProxyBinding::System => {
                return Err(anyhow!("System proxy binding does not use sing-box"));
            }
            SpaceProxyBinding::Direct { .. } => {
                default_tag = "direct".into();
            }
            SpaceProxyBinding::Node(node) => {
                outbounds.push(Self::build_node_outbound(node, "proxy", None)?);
                default_tag = "proxy".into();
            }
            SpaceProxyBinding::CustomNode(node_id) => {
                let node = custom_nodes
                    .iter()
                    .find(|n| n.id == *node_id)
                    .ok_or_else(|| anyhow!("Custom proxy node {node_id} not found"))?;
                outbounds.push(Self::build_node_outbound(node, "proxy", None)?);
                default_tag = "proxy".into();
            }
            SpaceProxyBinding::SavedProxy(profile_id) => {
                let profile = saved_proxies
                    .iter()
                    .find(|p| p.id == *profile_id)
                    .ok_or_else(|| anyhow!("Saved proxy chain {profile_id} not found"))?;
                if profile.chain_node_ids.is_empty() {
                    return Err(anyhow!("Proxy chain '{}' has no nodes", profile.name));
                }
                for (idx, nid) in profile.chain_node_ids.iter().enumerate() {
                    let node = custom_nodes
                        .iter()
                        .find(|n| n.id == *nid)
                        .ok_or_else(|| anyhow!("Chain node {nid} missing"))?;
                    let tag = format!("hop-{idx}");
                    let detour = if idx > 0 {
                        Some(format!("hop-{}", idx - 1))
                    } else {
                        None
                    };
                    outbounds.push(Self::build_node_outbound(node, &tag, detour.as_deref())?);
                }
                default_tag = format!("hop-{}", profile.chain_node_ids.len() - 1);
            }
        }

        outbounds.push(json!({ "type": "direct", "tag": "direct" }));

        let parsed = Self::parse_bypass_rules(bypass_rules);
        let mut route_rules: Vec<Value> = Vec::new();
        if bypass_local_networks {
            route_rules.push(json!({
                "ip_cidr": LOCAL_NETWORK_CIDRS,
                "outbound": "direct",
            }));
        }
        if !parsed.domains.is_empty() || !parsed.domain_suffixes.is_empty() {
            let mut rule = json!({ "outbound": "direct" });
            if !parsed.domains.is_empty() {
                rule["domain"] = json!(parsed.domains);
            }
            if !parsed.domain_suffixes.is_empty() {
                rule["domain_suffix"] = json!(parsed.domain_suffixes);
            }
            route_rules.push(rule);
        }
        if !parsed.ip_cidrs.is_empty() {
            route_rules.push(json!({
                "ip_cidr": parsed.ip_cidrs,
                "outbound": "direct",
            }));
        }

        let mut cfg = json!({
            "log": { "level": "warn", "timestamp": false },
            "inbounds": [
                {
                    "type": "mixed",
                    "tag": "mixed-in",
                    "listen": "127.0.0.1",
                    "listen_port": listen_port,
                    "sniff": false,
                }
            ],
            "outbounds": outbounds,
            "route": {
                "final": default_tag,
                "rules": route_rules,
            }
        });

        if let Some(api_port) = clash_api_port {
            cfg["experimental"] = json!({
                "clash_api": {
                    "external_controller": format!("127.0.0.1:{api_port}"),
                }
            });
        }

        Ok(cfg)
    }
}

struct RunningInstance {
    port: u16,
    config_hash: String,
    child: Child,
    config_path: PathBuf,
}

/// Manages per-Space `sing-box.exe` sidecars with automatic cleanup and Fail-Closed semantics.
pub struct SingBoxManager {
    binary_path: PathBuf,
    runtime_dir: PathBuf,
    instances: Arc<Mutex<HashMap<Uuid, RunningInstance>>>,
}

impl SingBoxManager {
    pub fn new(binary_path: PathBuf, runtime_dir: PathBuf) -> Self {
        Self {
            binary_path,
            runtime_dir,
            instances: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allocate_loopback_port() -> Result<u16> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        Ok(listener.local_addr()?.port())
    }

    /// Starts or hot-reloads the per-Space sing-box sidecar, returning AppliedProxyState.
    /// On any spawn/config failure, returns `AppliedProxyState::FailClosed` so traffic never leaks direct.
    pub fn ensure_space_proxy(
        &self,
        space_id: Uuid,
        binding: &SpaceProxyBinding,
        custom_nodes: &[ProxyNode],
        saved_proxies: &[SavedProxyProfile],
        bypass_local_networks: bool,
        bypass_rules: &[String],
    ) -> AppliedProxyState {
        if !binding.requires_sing_box() {
            self.stop_instance(space_id);
            return AppliedProxyState::System;
        }

        let bypass_list = SingBoxConfigBuilder::chromium_bypass_list(bypass_local_networks, bypass_rules);
        let port = {
            let guard = self.instances.lock().unwrap();
            guard
                .get(&space_id)
                .map(|inst| inst.port)
                .unwrap_or_else(|| Self::allocate_loopback_port().unwrap_or(0))
        };
        if port == 0 {
            return AppliedProxyState::FailClosed;
        }

        let cfg = match SingBoxConfigBuilder::build_config_json(
            port,
            binding,
            custom_nodes,
            saved_proxies,
            bypass_local_networks,
            bypass_rules,
            None,
        ) {
            Ok(v) => v,
            Err(_) => {
                self.stop_instance(space_id);
                return AppliedProxyState::FailClosed;
            }
        };

        let serialized = match serde_json::to_string_pretty(&cfg) {
            Ok(s) => s,
            Err(_) => return AppliedProxyState::FailClosed,
        };

        // Fast path: reuse healthy existing process with identical config.
        {
            let mut guard = self.instances.lock().unwrap();
            if let Some(inst) = guard.get_mut(&space_id) {
                if inst.config_hash == serialized && inst.child.try_wait().ok().flatten().is_none() {
                    return AppliedProxyState::LocalProxy {
                        port: inst.port,
                        bypass_list,
                    };
                }
            }
        }

        self.stop_instance(space_id);

        if std::fs::create_dir_all(&self.runtime_dir).is_err() {
            return AppliedProxyState::FailClosed;
        }
        let config_path = self.runtime_dir.join(format!("sing-box-{space_id}.json"));
        if std::fs::write(&config_path, &serialized).is_err() {
            return AppliedProxyState::FailClosed;
        }

        let mut cmd = Command::new(&self.binary_path);
        cmd.args(["run", "-c"])
            .arg(&config_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        match cmd.spawn() {
            Ok(child) => {
                let mut guard = self.instances.lock().unwrap();
                guard.insert(
                    space_id,
                    RunningInstance {
                        port,
                        config_hash: serialized,
                        child,
                        config_path,
                    },
                );
                AppliedProxyState::LocalProxy { port, bypass_list }
            }
            Err(_) => AppliedProxyState::FailClosed,
        }
    }

    pub fn stop_instance(&self, space_id: Uuid) {
        let mut guard = self.instances.lock().unwrap();
        if let Some(mut inst) = guard.remove(&space_id) {
            let _ = inst.child.kill();
            let _ = inst.child.wait();
            let _ = std::fs::remove_file(&inst.config_path);
        }
    }

    pub fn stop_all(&self) {
        let ids: Vec<Uuid> = {
            let guard = self.instances.lock().unwrap();
            guard.keys().copied().collect()
        };
        for id in ids {
            self.stop_instance(id);
        }
    }
}

impl Drop for SingBoxManager {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vless_node(id: Uuid) -> ProxyNode {
        ProxyNode {
            id,
            name: "Tokyo VLESS".into(),
            protocol_type: ProxyProtocol::Vless,
            server: "jp.example.com".into(),
            port: 443,
            username: None,
            password: None,
            uuid: Some("00000000-0000-0000-0000-000000000001".into()),
            method: None,
            flow: Some("xtls-rprx-vision".into()),
            network: None,
            tls_enabled: true,
            server_name: Some("www.apple.com".into()),
            allow_insecure: false,
            alpn: None,
            reality_public_key: Some("pubkey123".into()),
            reality_short_id: Some("abcd".into()),
            fingerprint: Some("chrome".into()),
            ws_path: None,
            ws_host: None,
            grpc_service_name: None,
            up_mbps: None,
            down_mbps: None,
            obfs_type: None,
            obfs_password: None,
            raw_outbound_json: None,
            congestion_control: None,
            udp_relay_mode: None,
        }
    }

    #[test]
    fn builds_vless_reality_and_bypass_rules() {
        let node = sample_vless_node(Uuid::new_v4());
        let cfg = SingBoxConfigBuilder::build_config_json(
            18900,
            &SpaceProxyBinding::Node(Box::new(node)),
            &[],
            &[],
            true,
            &["*.internal.corp".into(), "100.64.0.0/10".into()],
            Some(18901),
        )
        .unwrap();

        assert_eq!(cfg["inbounds"][0]["listen_port"], 18900);
        assert_eq!(cfg["outbounds"][0]["type"], "vless");
        assert_eq!(cfg["outbounds"][0]["tls"]["reality"]["enabled"], true);
        assert_eq!(cfg["experimental"]["clash_api"]["external_controller"], "127.0.0.1:18901");
    }

    #[test]
    fn fail_closed_points_to_unreachable_loopback_port() {
        let pref = AppliedProxyState::FailClosed.to_chromium_proxy_pref();
        assert_eq!(pref["mode"], "fixed_servers");
        assert_eq!(pref["server"], "http=127.0.0.1:1;https=127.0.0.1:1");
    }

    #[test]
    fn proxy_chain_builds_detour_hops() {
        let n1 = sample_vless_node(Uuid::new_v4());
        let mut n2 = sample_vless_node(Uuid::new_v4());
        n2.name = "Exit Socks".into();
        n2.protocol_type = ProxyProtocol::Socks5;
        n2.server = "us.example.com".into();
        n2.port = 1080;

        let profile = SavedProxyProfile {
            id: Uuid::new_v4(),
            name: "JP -> US".into(),
            chain_node_ids: vec![n1.id, n2.id],
        };

        let cfg = SingBoxConfigBuilder::build_config_json(
            18910,
            &SpaceProxyBinding::SavedProxy(profile.id),
            &[n1, n2],
            &[profile],
            false,
            &[],
            None,
        )
        .unwrap();

        assert_eq!(cfg["outbounds"][0]["tag"], "hop-0");
        assert_eq!(cfg["outbounds"][1]["tag"], "hop-1");
        assert_eq!(cfg["outbounds"][1]["detour"], "hop-0");
        assert_eq!(cfg["route"]["final"], "hop-1");
    }
}
