use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use url::Url;

/// Tracking query parameters stripped on top-level navigation when `block_third_party_trackers` is enabled
/// (mirrors WebKit's Link Tracking Protection / LinkSanitizer).
const TRACKING_QUERY_PARAMS: &[&str] = &[
    "fbclid",
    "gclid",
    "gbraid",
    "wbraid",
    "dclid",
    "msclkid",
    "yclid",
    "mc_cid",
    "mc_eid",
    "igshid",
    "mkt_tok",
    "_hsenc",
    "_hsmi",
    "vero_id",
    "spm",
    "utm_source",
    "utm_medium",
    "utm_campaign",
    "utm_term",
    "utm_content",
    "utm_id",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum CookiesPolicy {
    #[default]
    AllowAll,
    BlockThirdParty,
    BlockAll,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceAdBlockSettings {
    pub enabled: bool,
    pub block_regional: bool,
    pub block_annoyances: bool,
    pub advanced_blocking: bool,
    pub allowed_domains: Vec<String>,
}

impl Default for SpaceAdBlockSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            block_regional: true,
            block_annoyances: false,
            advanced_blocking: false,
            allowed_domains: Vec::new(),
        }
    }
}

impl SpaceAdBlockSettings {
    pub fn normalize_domain(raw: &str) -> Option<String> {
        let mut v = raw.trim().to_ascii_lowercase();
        if v.is_empty() {
            return None;
        }
        if let Some((_, rest)) = v.split_once("://") {
            v = rest.to_string();
        }
        if let Some((host, _)) = v.split_once('/') {
            v = host.to_string();
        }
        if let Some((host, _)) = v.split_once(':') {
            v = host.to_string();
        }
        v = v.trim_matches('.').to_string();
        if let Some(stripped) = v.strip_prefix("www.") {
            if !stripped.is_empty() {
                v = stripped.to_string();
            }
        }
        if v.is_empty() || v.contains(' ') {
            None
        } else {
            Some(v)
        }
    }

    pub fn is_host_allowed(&self, raw_host: &str) -> bool {
        let Some(host) = Self::normalize_domain(raw_host) else {
            return false;
        };
        self.allowed_domains.iter().any(|allowed| {
            Self::normalize_domain(allowed)
                .map(|a| host == a || host.ends_with(&format!(".{a}")))
                .unwrap_or(false)
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpacePrivacySettings {
    pub block_third_party_trackers: bool,
    pub block_fingerprinting: bool,
    pub ad_block: SpaceAdBlockSettings,
    pub cookies_policy: CookiesPolicy,
}

impl Default for SpacePrivacySettings {
    fn default() -> Self {
        Self {
            block_third_party_trackers: true,
            block_fingerprinting: false,
            ad_block: SpaceAdBlockSettings::default(),
            cookies_policy: CookiesPolicy::AllowAll,
        }
    }
}

impl SpacePrivacySettings {
    pub fn category_mask(&self) -> u8 {
        if !self.ad_block.enabled {
            return 0;
        }
        let mut mask = 1 << 0; // ads
        if self.block_third_party_trackers {
            mask |= 1 << 1; // privacy
        }
        if self.ad_block.block_regional {
            mask |= 1 << 2; // regional
        }
        if self.ad_block.block_annoyances {
            mask |= 1 << 3; // annoyances
        }
        mask
    }
}

/// Strips known cross-site tracking query parameters while preserving original order of benign params.
pub fn strip_tracking_params(raw_url: &str) -> Option<String> {
    let mut parsed = Url::parse(raw_url).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    if parsed.query().is_none() {
        return None;
    }

    let pairs: Vec<(String, String)> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let kept: Vec<(String, String)> = pairs
        .iter()
        .filter(|(k, _)| {
            let lower = k.to_ascii_lowercase();
            !TRACKING_QUERY_PARAMS.iter().any(|p| *p == lower)
        })
        .cloned()
        .collect();

    if kept.len() == pairs.len() {
        return None;
    }

    if kept.is_empty() {
        parsed.set_query(None);
    } else {
        let mut serializer = parsed.query_pairs_mut();
        serializer.clear();
        for (k, v) in kept {
            serializer.append_pair(&k, &v);
        }
    }
    Some(parsed.to_string())
}

pub struct AdBlockEngine {
    baseline_dir: PathBuf,
    engines_by_mask: RwLock<HashMap<u8, Engine>>,
}

impl AdBlockEngine {
    pub fn new(baseline_dir: PathBuf) -> Self {
        Self {
            baseline_dir,
            engines_by_mask: RwLock::new(HashMap::new()),
        }
    }

    fn bucket_files(mask: u8) -> Vec<&'static str> {
        let mut files = Vec::new();
        if (mask & (1 << 0)) != 0 {
            files.push("2_optimized.txt.gz");
            files.push("204_optimized.txt.gz");
        }
        if (mask & (1 << 1)) != 0 {
            files.push("3_optimized.txt.gz");
            files.push("118_optimized.txt.gz");
        }
        if (mask & (1 << 2)) != 0 {
            files.push("224_optimized.txt.gz");
        }
        if (mask & (1 << 3)) != 0 {
            files.push("14_optimized.txt.gz");
        }
        files
    }

    fn load_gzip_lines(path: &Path) -> Vec<String> {
        let Ok(file) = File::open(path) else {
            return Vec::new();
        };
        let reader = BufReader::new(GzDecoder::new(file));
        reader.lines().map_while(Result::ok).collect()
    }

    fn build_engine_for_mask(&self, mask: u8) -> Engine {
        let mut filter_set = FilterSet::new(false);
        for fname in Self::bucket_files(mask) {
            let lines = Self::load_gzip_lines(&self.baseline_dir.join(fname));
            if !lines.is_empty() {
                filter_set.add_filters(&lines, ParseOptions::default());
            }
        }
        Engine::new_with_filter_set(filter_set)
    }

    pub fn should_block(
        &self,
        request_url: &str,
        source_url: &str,
        request_type: &str,
        settings: &SpacePrivacySettings,
    ) -> bool {
        let mask = settings.category_mask();
        if mask == 0 {
            return false;
        }
        if let Ok(src) = Url::parse(source_url) {
            if let Some(host) = src.host_str() {
                if settings.ad_block.is_host_allowed(host) {
                    return false;
                }
            }
        }

        let Ok(req) = Request::new(request_url, source_url, request_type, "GET") else {
            return false;
        };

        // Fast read lock path
        {
            let guard = self.engines_by_mask.read().unwrap();
            if let Some(engine) = guard.get(&mask) {
                return engine.check_network_request(&req).matched;
            }
        }

        let engine = self.build_engine_for_mask(mask);
        let matched = engine.check_network_request(&req).matched;
        self.engines_by_mask.write().unwrap().insert(mask, engine);
        matched
    }

    /// Loads `extended-css.min.js` bundled in `resources/adblock/` for cosmetic filtering.
    pub fn extended_css_runtime(&self) -> Option<String> {
        std::fs::read_to_string(self.baseline_dir.join("extended-css.min.js")).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tracking_query_parameters_preserving_benign_ones() {
        let cleaned = strip_tracking_params(
            "https://example.com/article?id=42&utm_source=twitter&fbclid=abc123&page=2",
        )
        .unwrap();
        assert_eq!(cleaned, "https://example.com/article?id=42&page=2");

        assert_eq!(
            strip_tracking_params("https://example.com/clean?id=42"),
            None
        );
    }

    #[test]
    fn domain_allowlist_matches_apex_and_subdomains() {
        let mut settings = SpaceAdBlockSettings::default();
        settings.allowed_domains = vec!["Example.com".into()];
        assert!(settings.is_host_allowed("example.com"));
        assert!(settings.is_host_allowed("sub.example.com"));
        assert!(!settings.is_host_allowed("notexample.com"));
    }
}
