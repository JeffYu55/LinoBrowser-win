use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// MARK: - Downloads

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DownloadStatus {
    InProgress,
    Paused,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DownloadRecord {
    pub id: u32,
    pub space_id: Uuid,
    pub url: String,
    pub file_name: String,
    pub destination_path: PathBuf,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub status: DownloadStatus,
    pub started_at: DateTime<Utc>,
}

impl DownloadRecord {
    pub fn progress_ratio(&self) -> f64 {
        match self.total_bytes {
            Some(total) if total > 0 => (self.received_bytes as f64 / total as f64).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
}

// MARK: - Search Engines (matching all synced capsule logos)

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SearchEngine {
    pub id: String,
    pub name: String,
    pub alias: String,
    pub search_url_template: String,
    pub icon_asset: String,
}

impl SearchEngine {
    pub fn built_in_engines() -> Vec<Self> {
        vec![
            Self {
                id: "google".into(),
                name: "Google".into(),
                alias: "g".into(),
                search_url_template: "https://www.google.com/search?q={query}".into(),
                icon_asset: "google-capsule-logo.svg".into(),
            },
            Self {
                id: "bing".into(),
                name: "Bing".into(),
                alias: "b".into(),
                search_url_template: "https://www.bing.com/search?q={query}".into(),
                icon_asset: "bing-capsule-logo.svg".into(),
            },
            Self {
                id: "duckduckgo".into(),
                name: "DuckDuckGo".into(),
                alias: "ddg".into(),
                search_url_template: "https://duckduckgo.com/?q={query}".into(),
                icon_asset: "duckduckgo-capsule-logo.svg".into(),
            },
            Self {
                id: "kagi".into(),
                name: "Kagi".into(),
                alias: "k".into(),
                search_url_template: "https://kagi.com/search?q={query}".into(),
                icon_asset: "kagi-capsule-logo.svg".into(),
            },
            Self {
                id: "perplexity".into(),
                name: "Perplexity".into(),
                alias: "p".into(),
                search_url_template: "https://www.perplexity.ai/search?q={query}".into(),
                icon_asset: "perplexity-capsule-logo.png".into(),
            },
            Self {
                id: "claude".into(),
                name: "Claude".into(),
                alias: "c".into(),
                search_url_template: "https://claude.ai/new?q={query}".into(),
                icon_asset: "claude-capsule-logo.svg".into(),
            },
            Self {
                id: "chatgpt".into(),
                name: "ChatGPT".into(),
                alias: "gpt".into(),
                search_url_template: "https://chatgpt.com/?q={query}".into(),
                icon_asset: "opeai-black-capsule-logo.svg".into(),
            },
            Self {
                id: "gemini".into(),
                name: "Gemini".into(),
                alias: "gem".into(),
                search_url_template: "https://gemini.google.com/app?q={query}".into(),
                icon_asset: "gemini-color.png".into(),
            },
            Self {
                id: "grok".into(),
                name: "Grok".into(),
                alias: "grok".into(),
                search_url_template: "https://grok.com/?q={query}".into(),
                icon_asset: "grok-white-capsule-logo.svg".into(),
            },
            Self {
                id: "reddit".into(),
                name: "Reddit".into(),
                alias: "r".into(),
                search_url_template: "https://www.reddit.com/search/?q={query}".into(),
                icon_asset: "reddit-orange-capsule-logo.svg".into(),
            },
            Self {
                id: "x".into(),
                name: "X".into(),
                alias: "x".into(),
                search_url_template: "https://x.com/search?q={query}".into(),
                icon_asset: "x-capsule-logo.svg".into(),
            },
        ]
    }

    pub fn build_url(&self, query: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
        self.search_url_template.replace("{query}", &encoded)
    }
}

// MARK: - Per-Host Page Zoom (25% .. 500%)

pub const ZOOM_STEPS: &[f64] = &[
    0.25, 0.33, 0.50, 0.67, 0.75, 0.80, 0.90, 1.00, 1.10, 1.25, 1.50, 1.75, 2.00, 2.50, 3.00,
    4.00, 5.00,
];

#[derive(Debug, Default)]
pub struct PageZoomStore {
    by_host: HashMap<String, f64>,
}

impl PageZoomStore {
    pub fn factor_for(&self, host: &str) -> f64 {
        self.by_host
            .get(&host.to_ascii_lowercase())
            .copied()
            .unwrap_or(1.0)
    }

    pub fn zoom_in(&mut self, host: &str) -> f64 {
        let cur = self.factor_for(host);
        let next = ZOOM_STEPS
            .iter()
            .copied()
            .find(|&s| s > cur + 1e-6)
            .unwrap_or(5.0);
        self.set_factor(host, next)
    }

    pub fn zoom_out(&mut self, host: &str) -> f64 {
        let cur = self.factor_for(host);
        let next = ZOOM_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < cur - 1e-6)
            .unwrap_or(0.25);
        self.set_factor(host, next)
    }

    pub fn reset(&mut self, host: &str) -> f64 {
        self.by_host.remove(&host.to_ascii_lowercase());
        1.0
    }

    pub fn set_factor(&mut self, host: &str, factor: f64) -> f64 {
        let clamped = factor.clamp(0.25, 5.0);
        if (clamped - 1.0).abs() < 1e-6 {
            self.by_host.remove(&host.to_ascii_lowercase());
            1.0
        } else {
            self.by_host.insert(host.to_ascii_lowercase(), clamped);
            clamped
        }
    }

    /// Converts linear zoom factor (e.g. 1.25) into Chromium/CEF `SetZoomLevel` logarithmic units.
    pub fn to_cef_zoom_level(factor: f64) -> f64 {
        factor.clamp(0.25, 5.0).ln() / 1.2_f64.ln()
    }
}

// MARK: - Windows EdDSA Appcast / Auto-Update Manifest

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowsReleaseManifest {
    pub version: String,
    pub download_url: String,
    pub sha256: String,
    pub ed25519_signature: String,
    pub release_notes_en: String,
    pub release_notes_zh: String,
}

pub fn is_newer_semver(current: &str, candidate: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let clean = s.trim().trim_start_matches('v');
        let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(candidate) > parse(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps_and_cef_conversion() {
        let mut store = PageZoomStore::default();
        assert_eq!(store.factor_for("example.com"), 1.0);
        assert_eq!(store.zoom_in("example.com"), 1.10);
        assert_eq!(store.zoom_in("example.com"), 1.25);
        assert_eq!(store.zoom_out("example.com"), 1.10);
        assert_eq!(store.reset("example.com"), 1.0);
        assert!((PageZoomStore::to_cef_zoom_level(1.2) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn search_engines_and_semver_comparison() {
        let engines = SearchEngine::built_in_engines();
        assert!(engines.len() >= 10);
        assert_eq!(
            engines[0].build_url("lino browser"),
            "https://www.google.com/search?q=lino+browser"
        );
        assert!(is_newer_semver("1.7.7", "1.8.0"));
        assert!(!is_newer_semver("1.7.7", "1.7.7"));
    }
}
