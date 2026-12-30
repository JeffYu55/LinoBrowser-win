use std::collections::HashMap;

use anyhow::{anyhow, Result};
use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;
use uuid::Uuid;

use crate::proxy::{ProxyNode, ProxyProtocol};

fn decode_b64_flexible(input: &str) -> Result<String> {
    let trimmed = input.trim();
    for eng in [&STANDARD, &STANDARD_NO_PAD, &URL_SAFE, &URL_SAFE_NO_PAD] {
        if let Ok(bytes) = eng.decode(trimmed) {
            if let Ok(s) = String::from_utf8(bytes) {
                return Ok(s);
            }
        }
    }
    Err(anyhow!("Invalid base64 payload"))
}

fn empty_node(protocol_type: ProxyProtocol, server: String, port: u16, name: String) -> ProxyNode {
    ProxyNode {
        id: Uuid::new_v4(),
        name,
        protocol_type,
        server,
        port,
        username: None,
        password: None,
        uuid: None,
        method: None,
        flow: None,
        network: None,
        tls_enabled: false,
        server_name: None,
        allow_insecure: false,
        alpn: None,
        reality_public_key: None,
        reality_short_id: None,
        fingerprint: None,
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

fn query_map(url: &Url) -> HashMap<String, String> {
    url.query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn url_fragment_or_host(url: &Url, fallback: &str) -> String {
    url.fragment()
        .map(|f| percent_decode_simple(f))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

fn percent_decode_simple(raw: &str) -> String {
    url::form_urlencoded::parse(format!("k={raw}").as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| raw.to_string())
}

/// Parses a single proxy share link (`vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`, `hy2://`, `tuic://`, `socks5://`, `http://`, `https://`).
pub fn parse_proxy_uri(raw: &str) -> Result<ProxyNode> {
    let line = raw.trim();
    if line.is_empty() {
        return Err(anyhow!("Empty proxy URI"));
    }

    if let Some(rest) = line.strip_prefix("vmess://") {
        let decoded = decode_b64_flexible(rest)?;
        let v: Value = serde_json::from_str(&decoded)?;
        let server = v["add"].as_str().ok_or_else(|| anyhow!("vmess missing add"))?.to_string();
        let port = v["port"]
            .as_u64()
            .or_else(|| v["port"].as_str().and_then(|s| s.parse::<u64>().ok()))
            .ok_or_else(|| anyhow!("vmess missing port"))? as u16;
        let name = v["ps"].as_str().unwrap_or(&server).to_string();
        let mut node = empty_node(ProxyProtocol::Vmess, server, port, name);
        node.uuid = v["id"].as_str().map(String::from);
        node.method = v["scy"].as_str().map(String::from);
        node.network = v["net"].as_str().filter(|s| *s != "tcp").map(String::from);
        node.tls_enabled = v["tls"].as_str().map(|s| s == "tls").unwrap_or(false);
        node.server_name = v["sni"].as_str().filter(|s| !s.is_empty()).map(String::from);
        node.ws_path = v["path"].as_str().filter(|s| !s.is_empty()).map(String::from);
        node.ws_host = v["host"].as_str().filter(|s| !s.is_empty()).map(String::from);
        return Ok(node);
    }

    if let Some(rest) = line.strip_prefix("ss://") {
        let (main_part, frag) = rest.split_once('#').unwrap_or((rest, ""));
        let decoded_url = if main_part.contains('@') {
            let (userinfo, hostport) = main_part.split_once('@').unwrap();
            let creds = if userinfo.contains(':') {
                userinfo.to_string()
            } else {
                decode_b64_flexible(userinfo)?
            };
            format!("ss://{creds}@{hostport}")
        } else {
            format!("ss://{}", decode_b64_flexible(main_part)?)
        };
        let parsed = Url::parse(&decoded_url)?;
        let server = parsed.host_str().ok_or_else(|| anyhow!("ss missing host"))?.to_string();
        let port = parsed.port().unwrap_or(8388);
        let name = if !frag.is_empty() {
            percent_decode_simple(frag)
        } else {
            server.clone()
        };
        let mut node = empty_node(ProxyProtocol::Shadowsocks, server, port, name);
        node.method = Some(percent_decode_simple(parsed.username()));
        node.password = parsed.password().map(percent_decode_simple);
        return Ok(node);
    }

    let parsed = Url::parse(line)?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    let server = parsed.host_str().ok_or_else(|| anyhow!("Missing proxy host"))?.to_string();
    let q = query_map(&parsed);
    let name = url_fragment_or_host(&parsed, &server);

    match scheme.as_str() {
        "vless" => {
            let port = parsed.port().unwrap_or(443);
            let mut node = empty_node(ProxyProtocol::Vless, server, port, name);
            node.uuid = Some(parsed.username().to_string());
            node.flow = q.get("flow").cloned().filter(|s| !s.is_empty());
            let security = q.get("security").map(|s| s.as_str()).unwrap_or("");
            node.tls_enabled = security == "tls" || security == "reality";
            node.server_name = q.get("sni").cloned().filter(|s| !s.is_empty());
            node.fingerprint = q.get("fp").cloned().filter(|s| !s.is_empty());
            node.reality_public_key = q.get("pbk").cloned().filter(|s| !s.is_empty());
            node.reality_short_id = q.get("sid").cloned();
            node.allow_insecure = q.get("allowInsecure").map(|v| v == "1" || v == "true").unwrap_or(false);
            node.network = q.get("type").cloned().filter(|s| s != "tcp");
            node.ws_path = q.get("path").cloned();
            node.ws_host = q.get("host").cloned();
            node.grpc_service_name = q.get("serviceName").cloned();
            Ok(node)
        }
        "trojan" => {
            let port = parsed.port().unwrap_or(443);
            let mut node = empty_node(ProxyProtocol::Trojan, server, port, name);
            node.password = Some(percent_decode_simple(parsed.username()));
            node.tls_enabled = true;
            node.server_name = q.get("sni").cloned().filter(|s| !s.is_empty());
            node.allow_insecure = q.get("allowInsecure").map(|v| v == "1" || v == "true").unwrap_or(false);
            node.fingerprint = q.get("fp").cloned();
            node.network = q.get("type").cloned().filter(|s| s != "tcp");
            node.ws_path = q.get("path").cloned();
            node.ws_host = q.get("host").cloned();
            node.grpc_service_name = q.get("serviceName").cloned();
            Ok(node)
        }
        "hysteria2" | "hy2" => {
            let port = parsed.port().unwrap_or(443);
            let mut node = empty_node(ProxyProtocol::Hysteria2, server, port, name);
            node.password = Some(percent_decode_simple(parsed.username()));
            node.tls_enabled = true;
            node.server_name = q.get("sni").cloned().filter(|s| !s.is_empty());
            node.allow_insecure = q.get("insecure").map(|v| v == "1" || v == "true").unwrap_or(false);
            node.obfs_type = q.get("obfs").cloned().filter(|s| !s.is_empty());
            node.obfs_password = q.get("obfs-password").cloned();
            Ok(node)
        }
        "tuic" => {
            let port = parsed.port().unwrap_or(443);
            let mut node = empty_node(ProxyProtocol::Tuic, server, port, name);
            node.uuid = Some(parsed.username().to_string());
            node.password = parsed.password().map(percent_decode_simple);
            node.tls_enabled = true;
            node.server_name = q.get("sni").cloned();
            node.congestion_control = q.get("congestion_control").cloned();
            node.udp_relay_mode = q.get("udp_relay_mode").cloned();
            Ok(node)
        }
        "socks5" | "socks" => {
            let port = parsed.port().unwrap_or(1080);
            let mut node = empty_node(ProxyProtocol::Socks5, server, port, name);
            if !parsed.username().is_empty() {
                node.username = Some(percent_decode_simple(parsed.username()));
            }
            node.password = parsed.password().map(percent_decode_simple);
            Ok(node)
        }
        "http" | "https" => {
            let tls = scheme == "https";
            let port = parsed.port().unwrap_or(if tls { 443 } else { 8080 });
            let mut node = empty_node(ProxyProtocol::Http, server, port, name);
            node.tls_enabled = tls;
            if !parsed.username().is_empty() {
                node.username = Some(percent_decode_simple(parsed.username()));
            }
            node.password = parsed.password().map(percent_decode_simple);
            Ok(node)
        }
        _ => Err(anyhow!("Unsupported proxy scheme: {scheme}")),
    }
}

/// Parses plain multiline URI lists OR base64-encoded subscription payloads.
pub fn parse_subscription_payload(raw: &str) -> Vec<ProxyNode> {
    let trimmed = raw.trim();
    let expanded = if !trimmed.contains("://") {
        decode_b64_flexible(trimmed).unwrap_or_else(|_| trimmed.to_string())
    } else {
        trimmed.to_string()
    };

    expanded
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| parse_proxy_uri(line).ok())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GeoIpResolution {
    pub ip: String,
    pub country_code: String,
    pub timezone: String,
}

/// Resolves exit IP, country code, and IANA timezone through a Space's local sing-box proxy port.
pub async fn resolve_proxy_geoip(local_proxy_port: u16) -> Result<GeoIpResolution> {
    let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{local_proxy_port}"))?;
    let client = reqwest::Client::builder()
        .proxy(proxy)
        .timeout(std::time::Duration::from_secs(8))
        .build()?;

    let resp: Value = client
        .get("https://ipwho.is/")
        .send()
        .await?
        .json()
        .await?;

    let ip = resp["ip"].as_str().unwrap_or_default().to_string();
    let country_code = resp["country_code"].as_str().unwrap_or("US").to_string();
    let timezone = resp["timezone"]["id"]
        .as_str()
        .unwrap_or("UTC")
        .to_string();

    Ok(GeoIpResolution {
        ip,
        country_code,
        timezone,
    })
}

/// Queries sing-box's native Clash API `/proxies/{tag}/delay` endpoint for low-overhead latency testing.
pub async fn test_clash_api_delay(clash_api_port: u16, tag: &str) -> Result<u64> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .build()?;
    let url = format!(
        "http://127.0.0.1:{clash_api_port}/proxies/{tag}/delay?timeout=5000&url=https://www.gstatic.com/generate_204"
    );
    let resp: Value = client.get(url).send().await?.json().await?;
    resp["delay"]
        .as_u64()
        .ok_or_else(|| anyhow!("Clash API delay error: {resp}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vless_reality_uri() {
        let uri = "vless://11111111-2222-3333-4444-555555555555@jp.example.com:443?security=reality&sni=www.apple.com&fp=chrome&pbk=PUBKEY&sid=01ab&flow=xtls-rprx-vision#Tokyo%20Node";
        let node = parse_proxy_uri(uri).unwrap();
        assert_eq!(node.protocol_type, ProxyProtocol::Vless);
        assert_eq!(node.name, "Tokyo Node");
        assert_eq!(node.server, "jp.example.com");
        assert_eq!(node.port, 443);
        assert!(node.tls_enabled);
        assert_eq!(node.reality_public_key.as_deref(), Some("PUBKEY"));
        assert_eq!(node.flow.as_deref(), Some("xtls-rprx-vision"));
    }

    #[test]
    fn parses_vmess_ss_and_hysteria2_subscription() {
        let vmess_json = r#"{"v":"2","ps":"US VMess","add":"us.example.com","port":"443","id":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","net":"ws","path":"/ws","host":"us.example.com","tls":"tls"}"#;
        let vmess_uri = format!("vmess://{}", STANDARD.encode(vmess_json));
        let ss_creds = STANDARD_NO_PAD.encode("aes-256-gcm:secretpass");
        let ss_uri = format!("ss://{ss_creds}@sg.example.com:8388#Singapore");
        let hy2_uri = "hysteria2://my-pass@de.example.com:443?sni=de.example.com&obfs=salamander&obfs-password=obfspw#Frankfurt";

        let raw_sub = STANDARD.encode(format!("{vmess_uri}\n{ss_uri}\n{hy2_uri}\n"));
        let nodes = parse_subscription_payload(&raw_sub);
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[0].protocol_type, ProxyProtocol::Vmess);
        assert_eq!(nodes[1].protocol_type, ProxyProtocol::Shadowsocks);
        assert_eq!(nodes[1].method.as_deref(), Some("aes-256-gcm"));
        assert_eq!(nodes[2].protocol_type, ProxyProtocol::Hysteria2);
        assert_eq!(nodes[2].obfs_type.as_deref(), Some("salamander"));
    }
}
