use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::proxy::ProxyNode;

pub const DEFAULT_WIN_CHROME_MAJOR: &str = "136";
pub const DEFAULT_WIN_CHROME_FULL: &str = "136.0.7103.114";
pub const DEFAULT_WIN_CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/136.0.0.0 Safari/537.36";

/// Challenge frames exempted from fingerprint farbling so Turnstile / hCaptcha / reCAPTCHA pass cleanly.
pub const CHALLENGE_EXEMPT_DOMAINS: &[&str] = &[
    "challenges.cloudflare.com",
    "hcaptcha.com",
    "recaptcha.net",
    "arkoselabs.com",
    "funcaptcha.com",
    "geetest.com",
    "captcha-delivery.com",
    "awswaf.com",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowsDevicePreset {
    pub id: String,
    pub display_name: String,
    pub category: String,
    pub platform_version: String,
    pub architecture: String,
    pub bitness: String,
    pub hardware_concurrency: u32,
    pub device_memory: u32,
    pub webgl_vendor: String,
    pub webgl_renderer: String,
    pub user_agent: String,
    pub chrome_major: String,
    pub chrome_full_version: String,
}

impl WindowsDevicePreset {
    pub fn all_presets() -> Vec<Self> {
        vec![
            Self {
                id: "win11-rtx4060-16c".into(),
                display_name: "Windows 11 Desktop (RTX 4060, 16-core)".into(),
                category: "Desktop".into(),
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                webgl_vendor: "Google Inc. (NVIDIA)".into(),
                webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 (0x00002882) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-rtx3070-12c".into(),
                display_name: "Windows 11 Desktop (RTX 3070, 12-core)".into(),
                category: "Desktop".into(),
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 12,
                device_memory: 8,
                webgl_vendor: "Google Inc. (NVIDIA)".into(),
                webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 3070 (0x00002484) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-intel-iris-xe-8c".into(),
                display_name: "Windows 11 Laptop (Intel Iris Xe, 8-core)".into(),
                category: "Laptop".into(),
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 8,
                device_memory: 8,
                webgl_vendor: "Google Inc. (Intel)".into(),
                webgl_renderer: "ANGLE (Intel, Intel(R) Iris(R) Xe Graphics (0x00009A49) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-amd-rx7600-16c".into(),
                display_name: "Windows 11 Desktop (AMD RX 7600, 16-core)".into(),
                category: "Desktop".into(),
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                webgl_vendor: "Google Inc. (AMD)".into(),
                webgl_renderer: "ANGLE (AMD, AMD Radeon RX 7600 (0x00007480) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win10-intel-uhd630-8c".into(),
                display_name: "Windows 10 Workstation (Intel UHD 630, 8-core)".into(),
                category: "Workstation".into(),
                platform_version: "10.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 8,
                device_memory: 8,
                webgl_vendor: "Google Inc. (Intel)".into(),
                webgl_renderer: "ANGLE (Intel, Intel(R) UHD Graphics 630 (0x00003E92) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-amd-radeon-780m-16c".into(),
                display_name: "Windows 11 Laptop (AMD Radeon 780M, 16-core)".into(),
                category: "Laptop".into(),
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                webgl_vendor: "Google Inc. (AMD)".into(),
                webgl_renderer: "ANGLE (AMD, AMD Radeon(TM) 780M Graphics (0x000015BF) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
        ]
    }

    pub fn by_id(id: &str) -> Option<Self> {
        Self::all_presets().into_iter().find(|p| p.id == id)
    }

    pub fn default_for_space(space_id: Uuid) -> Self {
        let presets = Self::all_presets();
        let seed = deterministic_fingerprint_seed(space_id) as usize;
        presets[seed % presets.len()].clone()
    }
}

/// Exact FNV-1a 32-bit fingerprint seed matching macOS `BrowserEngineProfile.deterministicFingerprintSeed`.
pub fn deterministic_fingerprint_seed(identifier: Uuid) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in identifier.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    if h == 0 { 1 } else { h }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", content = "value", rename_all = "camelCase")]
pub enum TimezoneMode {
    FollowProxy,
    System,
    Custom(String),
}

impl Default for TimezoneMode {
    fn default() -> Self {
        Self::FollowProxy
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", content = "value", rename_all = "camelCase")]
pub enum LanguageMode {
    FollowTimezone,
    System,
    Custom(Vec<String>),
}

impl Default for LanguageMode {
    fn default() -> Self {
        Self::FollowTimezone
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum SpaceProxyBinding {
    System,
    Direct { bypass_system_proxy: bool },
    Node(Box<ProxyNode>),
    CustomNode(Uuid),
    SavedProxy(Uuid),
}

impl Default for SpaceProxyBinding {
    fn default() -> Self {
        Self::System
    }
}

impl SpaceProxyBinding {
    pub fn requires_sing_box(&self) -> bool {
        !matches!(self, Self::System)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEnvironmentSettings {
    pub is_isolation_enabled: bool,
    pub device_preset_id: String,
    pub is_ephemeral: bool,
    pub timezone_mode: TimezoneMode,
    pub language_mode: LanguageMode,
    pub font_isolation_enabled: bool,
    pub prevent_webrtc_leak: bool,
    pub proxy_binding: SpaceProxyBinding,
    pub resolved_proxy_timezone: Option<String>,
    pub resolved_proxy_country_code: Option<String>,
}

impl SpaceEnvironmentSettings {
    pub fn default_for_space(space_id: Uuid) -> Self {
        Self {
            is_isolation_enabled: false,
            device_preset_id: WindowsDevicePreset::default_for_space(space_id).id,
            is_ephemeral: false,
            timezone_mode: TimezoneMode::FollowProxy,
            language_mode: LanguageMode::FollowTimezone,
            font_isolation_enabled: true,
            prevent_webrtc_leak: true,
            proxy_binding: SpaceProxyBinding::System,
            resolved_proxy_timezone: None,
            resolved_proxy_country_code: None,
        }
    }

    pub fn effective_preset(&self) -> Option<WindowsDevicePreset> {
        if !self.is_isolation_enabled {
            return None;
        }
        WindowsDevicePreset::by_id(&self.device_preset_id)
            .or_else(|| WindowsDevicePreset::all_presets().into_iter().next())
    }

    pub fn effective_timezone(&self) -> Option<String> {
        if !self.is_isolation_enabled {
            return None;
        }
        match &self.timezone_mode {
            TimezoneMode::System => None,
            TimezoneMode::FollowProxy => self.resolved_proxy_timezone.clone(),
            TimezoneMode::Custom(tz) if !tz.trim().is_empty() => Some(tz.trim().to_string()),
            TimezoneMode::Custom(_) => None,
        }
    }

    pub fn effective_languages(&self) -> Option<Vec<String>> {
        if !self.is_isolation_enabled {
            return None;
        }
        match &self.language_mode {
            LanguageMode::System => None,
            LanguageMode::FollowTimezone => {
                if let Some(cc) = &self.resolved_proxy_country_code {
                    if !cc.is_empty() {
                        return Some(Self::languages_for_country(cc));
                    }
                }
                if let Some(tz) = self.effective_timezone() {
                    return Some(Self::languages_for_timezone(&tz));
                }
                Some(vec!["en-US".into(), "en".into()])
            }
            LanguageMode::Custom(langs) => {
                if langs.is_empty() {
                    Some(vec!["en-US".into(), "en".into()])
                } else {
                    Some(langs.clone())
                }
            }
        }
    }

    pub fn accept_language_header(&self) -> Option<String> {
        let langs = self.effective_languages()?;
        if langs.is_empty() {
            return None;
        }
        let parts: Vec<String> = langs
            .iter()
            .enumerate()
            .map(|(idx, lang)| {
                if idx == 0 {
                    lang.clone()
                } else {
                    let q = (1.0 - (idx as f64) * 0.1).max(0.1);
                    format!("{lang};q={q:.1}")
                }
            })
            .collect();
        Some(parts.join(","))
    }

    pub fn languages_for_country(code: &str) -> Vec<String> {
        match code.to_ascii_uppercase().as_str() {
            "JP" => vec!["ja-JP".into(), "ja".into(), "en-US".into(), "en".into()],
            "KR" => vec!["ko-KR".into(), "ko".into(), "en-US".into(), "en".into()],
            "CN" => vec!["zh-CN".into(), "zh".into(), "en-US".into(), "en".into()],
            "TW" => vec!["zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
            "HK" | "MO" => vec!["zh-HK".into(), "zh-TW".into(), "zh".into(), "en-US".into(), "en".into()],
            "SG" => vec!["en-SG".into(), "en-US".into(), "zh-CN".into()],
            "GB" => vec!["en-GB".into(), "en-US".into(), "en".into()],
            "DE" | "AT" => vec!["de-DE".into(), "de".into(), "en-US".into(), "en".into()],
            "CH" => vec!["de-CH".into(), "de".into(), "en-US".into(), "en".into()],
            "FR" => vec!["fr-FR".into(), "fr".into(), "en-US".into(), "en".into()],
            _ => vec!["en-US".into(), "en".into()],
        }
    }

    pub fn languages_for_timezone(tz: &str) -> Vec<String> {
        let lower = tz.to_ascii_lowercase();
        if lower.starts_with("asia/tokyo") {
            return Self::languages_for_country("JP");
        }
        if lower.starts_with("asia/seoul") {
            return Self::languages_for_country("KR");
        }
        if lower.starts_with("asia/shanghai") || lower.starts_with("asia/chongqing") {
            return Self::languages_for_country("CN");
        }
        if lower.starts_with("asia/taipei") || lower.starts_with("asia/hong_kong") {
            return Self::languages_for_country("TW");
        }
        if lower.starts_with("asia/singapore") {
            return Self::languages_for_country("SG");
        }
        if lower.starts_with("europe/london") {
            return Self::languages_for_country("GB");
        }
        if lower.starts_with("europe/berlin") || lower.starts_with("europe/zurich") {
            return Self::languages_for_country("DE");
        }
        if lower.starts_with("europe/paris") {
            return Self::languages_for_country("FR");
        }
        vec!["en-US".into(), "en".into()]
    }

    /// Serializes the exact C++ kernel config passed to `CefRequestContext::SetLinoSpaceConfig`.
    pub fn to_kernel_config(
        &self,
        space_id: Uuid,
        enable_gpc: bool,
        block_fingerprinting: bool,
    ) -> LinoSpaceKernelConfig {
        let preset = self.effective_preset();
        let langs = self.effective_languages();
        let primary_lang = langs
            .as_ref()
            .and_then(|l| l.first())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let allow_cjk_fonts = !self.font_isolation_enabled
            || primary_lang.starts_with("zh")
            || primary_lang.starts_with("ja")
            || primary_lang.starts_with("ko");

        LinoSpaceKernelConfig {
            space_id: space_id.to_string(),
            isolation_enabled: self.is_isolation_enabled || block_fingerprinting,
            fp_seed: deterministic_fingerprint_seed(space_id),
            font_isolation_enabled: self.is_isolation_enabled && self.font_isolation_enabled,
            allow_cjk_system_fonts: allow_cjk_fonts,
            prevent_webrtc_leak: !self.is_isolation_enabled || self.prevent_webrtc_leak,
            disable_dns_prefetch: self.is_isolation_enabled || self.proxy_binding.requires_sing_box(),
            enable_gpc,
            timezone_override: self.effective_timezone(),
            languages: langs.unwrap_or_default(),
            accept_language: self.accept_language_header(),
            user_agent: preset.as_ref().map(|p| p.user_agent.clone()),
            platform_version: preset.as_ref().map(|p| p.platform_version.clone()),
            hardware_concurrency: preset.as_ref().map(|p| p.hardware_concurrency),
            device_memory: preset.as_ref().map(|p| p.device_memory),
            webgl_vendor: preset.as_ref().map(|p| p.webgl_vendor.clone()),
            webgl_renderer: preset.as_ref().map(|p| p.webgl_renderer.clone()),
            chrome_major: preset.as_ref().map(|p| p.chrome_major.clone()),
            chrome_full_version: preset.as_ref().map(|p| p.chrome_full_version.clone()),
            challenge_exempt_domains: CHALLENGE_EXEMPT_DOMAINS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        }
    }
}

/// JSON payload consumed by patched Chromium/CEF (`patches/cef/001-expose-space-env-config-api.patch`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LinoSpaceKernelConfig {
    pub space_id: String,
    pub isolation_enabled: bool,
    pub fp_seed: u32,
    pub font_isolation_enabled: bool,
    pub allow_cjk_system_fonts: bool,
    pub prevent_webrtc_leak: bool,
    pub disable_dns_prefetch: bool,
    pub enable_gpc: bool,
    pub timezone_override: Option<String>,
    pub languages: Vec<String>,
    pub accept_language: Option<String>,
    pub user_agent: Option<String>,
    pub platform_version: Option<String>,
    pub hardware_concurrency: Option<u32>,
    pub device_memory: Option<u32>,
    pub webgl_vendor: Option<String>,
    pub webgl_renderer: Option<String>,
    pub chrome_major: Option<String>,
    pub chrome_full_version: Option<String>,
    pub challenge_exempt_domains: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_seed_is_stable_and_distinct() {
        let a = Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap();
        let b = Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap();
        assert_eq!(deterministic_fingerprint_seed(a), deterministic_fingerprint_seed(a));
        assert_ne!(deterministic_fingerprint_seed(a), deterministic_fingerprint_seed(b));
        assert_ne!(deterministic_fingerprint_seed(a), 0);
    }

    #[test]
    fn kernel_config_hides_cjk_fonts_for_en_locale_and_allows_for_jp() {
        let id = Uuid::new_v4();
        let mut env = SpaceEnvironmentSettings::default_for_space(id);
        env.is_isolation_enabled = true;
        env.font_isolation_enabled = true;
        env.resolved_proxy_country_code = Some("US".into());
        env.resolved_proxy_timezone = Some("America/New_York".into());

        let us_cfg = env.to_kernel_config(id, true, false);
        assert!(us_cfg.font_isolation_enabled);
        assert!(!us_cfg.allow_cjk_system_fonts);
        assert_eq!(us_cfg.timezone_override.as_deref(), Some("America/New_York"));
        assert_eq!(us_cfg.accept_language.as_deref(), Some("en-US,en;q=0.9"));

        env.resolved_proxy_country_code = Some("JP".into());
        env.resolved_proxy_timezone = Some("Asia/Tokyo".into());
        let jp_cfg = env.to_kernel_config(id, true, false);
        assert!(jp_cfg.allow_cjk_system_fonts);
        assert_eq!(jp_cfg.languages[0], "ja-JP");
    }
}
