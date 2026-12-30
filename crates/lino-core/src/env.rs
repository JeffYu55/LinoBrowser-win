use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::proxy::ProxyNode;

pub const DEFAULT_WIN_CHROME_MAJOR: &str = "159";
pub const DEFAULT_WIN_CHROME_FULL: &str = "159.0.8154.113";
pub const DEFAULT_WIN_CHROME_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

/// Upstream Chromium `GenerateBrandVersionList` dynamic GREASE algorithm
/// (`components/embedder_support/user_agent_utils.cc`).
/// Guarantees authentic GREASE brand strings, versions, and permutation order for any Chromium milestone (159, 160, ...).
pub fn generate_chromium_grease_brand_headers(major_str: &str, full_version: &str) -> (String, String) {
    const GREASY_CHARS: &[char] = &[' ', '(', ':', '-', '.', '/', ')', ';', '=', '?', '_'];
    const GREASY_VERSIONS: &[&str] = &["8", "99", "24"];
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];

    let seed: usize = major_str.parse().unwrap_or(159);
    let grease_brand = format!(
        "Not{}A{}Brand",
        GREASY_CHARS[seed % GREASY_CHARS.len()],
        GREASY_CHARS[(seed + 1) % GREASY_CHARS.len()]
    );
    let grease_ver = GREASY_VERSIONS[seed % GREASY_VERSIONS.len()];
    let grease_full = format!("{grease_ver}.0.0.0");

    let short_entries = [
        format!("\"{grease_brand}\";v=\"{grease_ver}\""),
        format!("\"Chromium\";v=\"{major_str}\""),
        format!("\"Google Chrome\";v=\"{major_str}\""),
    ];
    let full_entries = [
        format!("\"{grease_brand}\";v=\"{grease_full}\""),
        format!("\"Chromium\";v=\"{full_version}\""),
        format!("\"Google Chrome\";v=\"{full_version}\""),
    ];

    let order = ORDERS[seed % ORDERS.len()];
    let sec_ch_ua = format!(
        "{}, {}, {}",
        short_entries[order[0]], short_entries[order[1]], short_entries[order[2]]
    );
    let sec_ch_ua_full = format!(
        "{}, {}, {}",
        full_entries[order[0]], full_entries[order[1]], full_entries[order[2]]
    );
    (sec_ch_ua, sec_ch_ua_full)
}

/// Challenge frames exempted from active noise farbling so Turnstile / hCaptcha / reCAPTCHA / DataDome pass cleanly.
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum WebGpuSpoofMode {
    /// Spoofs GPUAdapterInfo (vendor, architecture) and limits to match the Space's WebGL preset 1:1.
    #[default]
    MatchPreset,
    /// Disables `navigator.gpu` (`requestAdapter()` resolves to `null`) for strict lockdown Spaces.
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebGlLimitsProfile {
    pub max_texture_size: u32,
    pub max_cube_map_texture_size: u32,
    pub max_renderbuffer_size: u32,
    pub max_viewport_width: u32,
    pub max_viewport_height: u32,
    pub max_vertex_attribs: u32,
    pub max_vertex_uniform_vectors: u32,
    pub max_fragment_uniform_vectors: u32,
    pub max_varying_vectors: u32,
    pub max_combined_texture_image_units: u32,
    pub max_vertex_texture_image_units: u32,
    pub max_samples: u32,
}

impl WebGlLimitsProfile {
    pub fn d3d11_discrete_gpu() -> Self {
        Self {
            max_texture_size: 16384,
            max_cube_map_texture_size: 16384,
            max_renderbuffer_size: 16384,
            max_viewport_width: 32767,
            max_viewport_height: 32767,
            max_vertex_attribs: 16,
            max_vertex_uniform_vectors: 4096,
            max_fragment_uniform_vectors: 1024,
            max_varying_vectors: 30,
            max_combined_texture_image_units: 32,
            max_vertex_texture_image_units: 16,
            max_samples: 8,
        }
    }

    pub fn d3d11_integrated_gpu() -> Self {
        Self {
            max_texture_size: 16384,
            max_cube_map_texture_size: 16384,
            max_renderbuffer_size: 16384,
            max_viewport_width: 16384,
            max_viewport_height: 16384,
            max_vertex_attribs: 16,
            max_vertex_uniform_vectors: 4096,
            max_fragment_uniform_vectors: 1024,
            max_varying_vectors: 30,
            max_combined_texture_image_units: 32,
            max_vertex_texture_image_units: 16,
            max_samples: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScreenProfile {
    pub width: u32,
    pub height: u32,
    /// Windows taskbar logical height (48px on Win11, 40px on Win10).
    pub taskbar_height: u32,
    pub device_pixel_ratio: f64,
    pub color_depth: u32,
    pub color_gamut: String,
    pub hdr_supported: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowsDevicePreset {
    pub id: String,
    pub display_name: String,
    /// "Desktop", "Laptop", or "Workstation"
    pub category: String,
    /// true = Windows 11 (`15.0.0`, allows Segoe UI Variable), false = Windows 10 (`10.0.0`, hides Win11-only fonts)
    pub is_windows_11: bool,
    pub platform_version: String,
    pub architecture: String,
    pub bitness: String,
    pub hardware_concurrency: u32,
    /// Strictly W3C Device Memory spec bucket: {2, 4, 8}
    pub device_memory: u32,
    pub max_touch_points: u32,
    pub has_battery: bool,
    pub has_webcam: bool,
    pub storage_quota_gb: u32,
    pub webgl_vendor: String,
    pub webgl_renderer: String,
    pub webgl_limits: WebGlLimitsProfile,
    pub webgpu_vendor: String,
    pub webgpu_architecture: String,
    pub screen: ScreenProfile,
    pub user_agent: String,
    pub chrome_major: String,
    pub chrome_full_version: String,
}

impl WindowsDevicePreset {
    pub fn all_presets() -> Vec<Self> {
        vec![
            Self {
                id: "win11-rtx4060-16c".into(),
                display_name: "Windows 11 Desktop (RTX 4060, 16-core, 2K)".into(),
                category: "Desktop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: false,
                has_webcam: false,
                storage_quota_gb: 512,
                webgl_vendor: "Google Inc. (NVIDIA)".into(),
                webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 4060 (0x00002882) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_discrete_gpu(),
                webgpu_vendor: "nvidia".into(),
                webgpu_architecture: "ada-lovelace".into(),
                screen: ScreenProfile {
                    width: 2560,
                    height: 1440,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.25,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-rtx4070-20c".into(),
                display_name: "Windows 11 Desktop (RTX 4070, 20-core, 4K)".into(),
                category: "Desktop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 20,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: false,
                has_webcam: true,
                storage_quota_gb: 1024,
                webgl_vendor: "Google Inc. (NVIDIA)".into(),
                webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 4070 (0x00002786) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_discrete_gpu(),
                webgpu_vendor: "nvidia".into(),
                webgpu_architecture: "ada-lovelace".into(),
                screen: ScreenProfile {
                    width: 2560,
                    height: 1440,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.5,
                    color_depth: 24,
                    color_gamut: "p3".into(),
                    hdr_supported: true,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-rtx3070-12c".into(),
                display_name: "Windows 11 Desktop (RTX 3070, 12-core, 1080p)".into(),
                category: "Desktop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 12,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: false,
                has_webcam: false,
                storage_quota_gb: 512,
                webgl_vendor: "Google Inc. (NVIDIA)".into(),
                webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce RTX 3070 (0x00002484) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_discrete_gpu(),
                webgpu_vendor: "nvidia".into(),
                webgpu_architecture: "ampere".into(),
                screen: ScreenProfile {
                    width: 1920,
                    height: 1080,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.0,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-intel-iris-xe-8c".into(),
                display_name: "Windows 11 Laptop (Intel Iris Xe, 8-core)".into(),
                category: "Laptop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 8,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: true,
                has_webcam: true,
                storage_quota_gb: 256,
                webgl_vendor: "Google Inc. (Intel)".into(),
                webgl_renderer: "ANGLE (Intel, Intel(R) Iris(R) Xe Graphics (0x00009A49) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_integrated_gpu(),
                webgpu_vendor: "intel".into(),
                webgpu_architecture: "gen-12lp".into(),
                screen: ScreenProfile {
                    width: 1536,
                    height: 864,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.25,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-intel-arc-14c".into(),
                display_name: "Windows 11 Ultrabook (Intel Arc Graphics, 14-core)".into(),
                category: "Laptop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 14,
                device_memory: 8,
                max_touch_points: 10,
                has_battery: true,
                has_webcam: true,
                storage_quota_gb: 512,
                webgl_vendor: "Google Inc. (Intel)".into(),
                webgl_renderer: "ANGLE (Intel, Intel(R) Arc(TM) Graphics (0x00007D55) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_integrated_gpu(),
                webgpu_vendor: "intel".into(),
                webgpu_architecture: "xe-lpg".into(),
                screen: ScreenProfile {
                    width: 1920,
                    height: 1200,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.5,
                    color_depth: 24,
                    color_gamut: "p3".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-amd-rx7600-16c".into(),
                display_name: "Windows 11 Desktop (AMD RX 7600, 16-core)".into(),
                category: "Desktop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: false,
                has_webcam: false,
                storage_quota_gb: 512,
                webgl_vendor: "Google Inc. (AMD)".into(),
                webgl_renderer: "ANGLE (AMD, AMD Radeon RX 7600 (0x00007480) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_discrete_gpu(),
                webgpu_vendor: "amd".into(),
                webgpu_architecture: "rdna-3".into(),
                screen: ScreenProfile {
                    width: 1920,
                    height: 1080,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.0,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win10-intel-uhd630-8c".into(),
                display_name: "Windows 10 Workstation (Intel UHD 630, 8-core)".into(),
                category: "Workstation".into(),
                is_windows_11: false,
                platform_version: "10.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 8,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: false,
                has_webcam: false,
                storage_quota_gb: 256,
                webgl_vendor: "Google Inc. (Intel)".into(),
                webgl_renderer: "ANGLE (Intel, Intel(R) UHD Graphics 630 (0x00003E92) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_integrated_gpu(),
                webgpu_vendor: "intel".into(),
                webgpu_architecture: "gen-9".into(),
                screen: ScreenProfile {
                    width: 1920,
                    height: 1080,
                    taskbar_height: 40,
                    device_pixel_ratio: 1.0,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
                user_agent: DEFAULT_WIN_CHROME_UA.into(),
                chrome_major: DEFAULT_WIN_CHROME_MAJOR.into(),
                chrome_full_version: DEFAULT_WIN_CHROME_FULL.into(),
            },
            Self {
                id: "win11-amd-radeon-780m-16c".into(),
                display_name: "Windows 11 Laptop (AMD Radeon 780M, 16-core)".into(),
                category: "Laptop".into(),
                is_windows_11: true,
                platform_version: "15.0.0".into(),
                architecture: "x86".into(),
                bitness: "64".into(),
                hardware_concurrency: 16,
                device_memory: 8,
                max_touch_points: 0,
                has_battery: true,
                has_webcam: true,
                storage_quota_gb: 512,
                webgl_vendor: "Google Inc. (AMD)".into(),
                webgl_renderer: "ANGLE (AMD, AMD Radeon(TM) 780M Graphics (0x000015BF) Direct3D11 vs_5_0 ps_5_0, D3D11)".into(),
                webgl_limits: WebGlLimitsProfile::d3d11_integrated_gpu(),
                webgpu_vendor: "amd".into(),
                webgpu_architecture: "rdna-3".into(),
                screen: ScreenProfile {
                    width: 1707,
                    height: 1067,
                    taskbar_height: 48,
                    device_pixel_ratio: 1.5,
                    color_depth: 24,
                    color_gamut: "srgb".into(),
                    hdr_supported: false,
                },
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

/// Generates a fresh non-zero random 32-bit fingerprint seed when rotating a Space's identity.
pub fn generate_rotated_fingerprint_seed() -> u32 {
    deterministic_fingerprint_seed(Uuid::new_v4())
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

/// Regional CJK font pack selector preventing e.g. Simplified Chinese fonts from leaking in a Tokyo Space.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RegionalFontPack {
    WesternOnly,
    ChineseSimplified,
    ChineseTraditional,
    Japanese,
    Korean,
    AllCjk,
}

impl RegionalFontPack {
    pub fn from_primary_language(primary_lang: &str, font_isolation_enabled: bool) -> Self {
        if !font_isolation_enabled {
            return Self::AllCjk;
        }
        let lower = primary_lang.to_ascii_lowercase();
        if lower.starts_with("zh-tw") || lower.starts_with("zh-hk") || lower.starts_with("zh-mo") || lower.starts_with("zh-hant") {
            Self::ChineseTraditional
        } else if lower.starts_with("zh") {
            Self::ChineseSimplified
        } else if lower.starts_with("ja") {
            Self::Japanese
        } else if lower.starts_with("ko") {
            Self::Korean
        } else {
            Self::WesternOnly
        }
    }

    pub fn as_code(&self) -> &'static str {
        match self {
            Self::WesternOnly => "western",
            Self::ChineseSimplified => "zh-CN",
            Self::ChineseTraditional => "zh-TW",
            Self::Japanese => "ja-JP",
            Self::Korean => "ko-KR",
            Self::AllCjk => "all-cjk",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpeechVoiceEntry {
    pub name: String,
    pub voice_uri: String,
    pub lang: String,
    pub local_service: bool,
    pub is_default: bool,
}

pub fn windows_speech_voices_for_locale(primary_lang: &str) -> Vec<SpeechVoiceEntry> {
    fn push_voice(voices: &mut Vec<SpeechVoiceEntry>, name: &str, lang: &str, is_default: bool) {
        voices.push(SpeechVoiceEntry {
            name: name.to_string(),
            voice_uri: name.to_string(),
            lang: lang.to_string(),
            local_service: true,
            is_default,
        });
    }

    let lower = primary_lang.to_ascii_lowercase();
    let mut voices = Vec::new();

    if lower.starts_with("zh-tw") || lower.starts_with("zh-hk") {
        push_voice(&mut voices, "Microsoft Hanhan - Chinese (Traditional, Taiwan)", "zh-TW", true);
        push_voice(&mut voices, "Microsoft Yating - Chinese (Traditional, Taiwan)", "zh-TW", false);
        push_voice(&mut voices, "Microsoft Zhiwei - Chinese (Traditional, Taiwan)", "zh-TW", false);
    } else if lower.starts_with("zh") {
        push_voice(&mut voices, "Microsoft Huihui - Chinese (Simplified, PRC)", "zh-CN", true);
        push_voice(&mut voices, "Microsoft Kangkang - Chinese (Simplified, PRC)", "zh-CN", false);
        push_voice(&mut voices, "Microsoft Yaoyao - Chinese (Simplified, PRC)", "zh-CN", false);
    } else if lower.starts_with("ja") {
        push_voice(&mut voices, "Microsoft Haruka - Japanese (Japan)", "ja-JP", true);
        push_voice(&mut voices, "Microsoft Ichiro - Japanese (Japan)", "ja-JP", false);
        push_voice(&mut voices, "Microsoft Ayumi - Japanese (Japan)", "ja-JP", false);
    } else if lower.starts_with("ko") {
        push_voice(&mut voices, "Microsoft Heami - Korean (Korea)", "ko-KR", true);
    } else if lower.starts_with("de") {
        push_voice(&mut voices, "Microsoft Hedda - German (Germany)", "de-DE", true);
        push_voice(&mut voices, "Microsoft Stefan - German (Germany)", "de-DE", false);
    } else if lower.starts_with("fr") {
        push_voice(&mut voices, "Microsoft Hortense - French (France)", "fr-FR", true);
        push_voice(&mut voices, "Microsoft Paul - French (France)", "fr-FR", false);
    } else if lower.starts_with("en-gb") {
        push_voice(&mut voices, "Microsoft Hazel - English (United Kingdom)", "en-GB", true);
        push_voice(&mut voices, "Microsoft George - English (United Kingdom)", "en-GB", false);
    }

    let en_is_default = voices.is_empty();
    push_voice(&mut voices, "Microsoft David - English (United States)", "en-US", en_is_default);
    push_voice(&mut voices, "Microsoft Mark - English (United States)", "en-US", false);
    push_voice(&mut voices, "Microsoft Zira - English (United States)", "en-US", false);
    voices
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SpaceEnvironmentSettings {
    pub is_isolation_enabled: bool,
    pub device_preset_id: String,
    pub is_ephemeral: bool,
    /// Optional rotated seed overriding `deterministic_fingerprint_seed(space_id)`.
    #[serde(default)]
    pub custom_fp_seed: Option<u32>,
    #[serde(default)]
    pub webgpu_mode: WebGpuSpoofMode,
    #[serde(default = "default_true")]
    pub screen_isolation_enabled: bool,
    #[serde(default = "default_true")]
    pub client_rects_farbling_enabled: bool,
    #[serde(default = "default_true")]
    pub media_devices_spoof_enabled: bool,
    #[serde(default = "default_true")]
    pub speech_voices_isolation_enabled: bool,
    pub timezone_mode: TimezoneMode,
    pub language_mode: LanguageMode,
    pub font_isolation_enabled: bool,
    pub prevent_webrtc_leak: bool,
    pub proxy_binding: SpaceProxyBinding,
    pub resolved_proxy_timezone: Option<String>,
    pub resolved_proxy_country_code: Option<String>,
}

fn default_true() -> bool {
    true
}

impl SpaceEnvironmentSettings {
    pub fn default_for_space(space_id: Uuid) -> Self {
        Self {
            is_isolation_enabled: false,
            device_preset_id: WindowsDevicePreset::default_for_space(space_id).id,
            is_ephemeral: false,
            custom_fp_seed: None,
            webgpu_mode: WebGpuSpoofMode::MatchPreset,
            screen_isolation_enabled: true,
            client_rects_farbling_enabled: true,
            media_devices_spoof_enabled: true,
            speech_voices_isolation_enabled: true,
            timezone_mode: TimezoneMode::FollowProxy,
            language_mode: LanguageMode::FollowTimezone,
            font_isolation_enabled: true,
            prevent_webrtc_leak: true,
            proxy_binding: SpaceProxyBinding::System,
            resolved_proxy_timezone: None,
            resolved_proxy_country_code: None,
        }
    }

    pub fn effective_fp_seed(&self, space_id: Uuid) -> u32 {
        self.custom_fp_seed
            .filter(|&s| s != 0)
            .unwrap_or_else(|| deterministic_fingerprint_seed(space_id))
    }

    pub fn rotate_fp_seed(&mut self) -> u32 {
        let next = generate_rotated_fingerprint_seed();
        self.custom_fp_seed = Some(next);
        next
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

    /// Serializes the full 14-dimension C++ kernel config passed to `CefRequestContext::SetLinoSpaceConfig`.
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
            .unwrap_or_else(|| "en-us".into());

        let regional_pack = RegionalFontPack::from_primary_language(&primary_lang, self.font_isolation_enabled);
        let allow_cjk_fonts = regional_pack != RegionalFontPack::WesternOnly;
        let is_win11 = preset.as_ref().map(|p| p.is_windows_11).unwrap_or(true);
        let fp_seed = self.effective_fp_seed(space_id);

        let voices = if self.is_isolation_enabled && self.speech_voices_isolation_enabled {
            windows_speech_voices_for_locale(&primary_lang)
        } else {
            Vec::new()
        };

        LinoSpaceKernelConfig {
            space_id: space_id.to_string(),
            isolation_enabled: self.is_isolation_enabled || block_fingerprinting,
            fp_seed,
            is_windows_11: is_win11,
            font_isolation_enabled: self.is_isolation_enabled && self.font_isolation_enabled,
            allow_cjk_system_fonts: allow_cjk_fonts,
            regional_font_pack: regional_pack.as_code().to_string(),
            client_rects_farbling_enabled: self.is_isolation_enabled && self.client_rects_farbling_enabled,
            prevent_webrtc_leak: !self.is_isolation_enabled || self.prevent_webrtc_leak,
            disable_dns_prefetch: self.is_isolation_enabled || self.proxy_binding.requires_sing_box(),
            hide_automation_webdriver: true,
            enable_gpc,
            timezone_override: self.effective_timezone(),
            languages: langs.unwrap_or_default(),
            accept_language: self.accept_language_header(),
            user_agent: preset.as_ref().map(|p| p.user_agent.clone()),
            platform_version: preset.as_ref().map(|p| p.platform_version.clone()),
            hardware_concurrency: preset.as_ref().map(|p| p.hardware_concurrency),
            device_memory: preset.as_ref().map(|p| p.device_memory),
            max_touch_points: preset.as_ref().map(|p| p.max_touch_points),
            has_battery: preset.as_ref().map(|p| p.has_battery).unwrap_or(false),
            has_webcam: preset.as_ref().map(|p| p.has_webcam).unwrap_or(true),
            media_devices_spoof_enabled: self.is_isolation_enabled && self.media_devices_spoof_enabled,
            storage_quota_bytes: preset
                .as_ref()
                .map(|p| (p.storage_quota_gb as u64) * 1024 * 1024 * 1024)
                .unwrap_or(512 * 1024 * 1024 * 1024),
            webgl_vendor: preset.as_ref().map(|p| p.webgl_vendor.clone()),
            webgl_renderer: preset.as_ref().map(|p| p.webgl_renderer.clone()),
            webgl_limits: preset.as_ref().map(|p| p.webgl_limits.clone()),
            webgpu_mode: self.webgpu_mode,
            webgpu_vendor: preset.as_ref().map(|p| p.webgpu_vendor.clone()),
            webgpu_architecture: preset.as_ref().map(|p| p.webgpu_architecture.clone()),
            screen: if self.is_isolation_enabled && self.screen_isolation_enabled {
                preset.as_ref().map(|p| p.screen.clone())
            } else {
                None
            },
            speech_voices: voices,
            chrome_major: preset.as_ref().map(|p| p.chrome_major.clone()),
            chrome_full_version: preset.as_ref().map(|p| p.chrome_full_version.clone()),
            challenge_exempt_domains: CHALLENGE_EXEMPT_DOMAINS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        }
    }
}

/// Complete 14-dimension JSON payload consumed by patched Chromium/CEF.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LinoSpaceKernelConfig {
    pub space_id: String,
    pub isolation_enabled: bool,
    pub fp_seed: u32,
    pub is_windows_11: bool,
    pub font_isolation_enabled: bool,
    pub allow_cjk_system_fonts: bool,
    pub regional_font_pack: String,
    pub client_rects_farbling_enabled: bool,
    pub prevent_webrtc_leak: bool,
    pub disable_dns_prefetch: bool,
    pub hide_automation_webdriver: bool,
    pub enable_gpc: bool,
    pub timezone_override: Option<String>,
    pub languages: Vec<String>,
    pub accept_language: Option<String>,
    pub user_agent: Option<String>,
    pub platform_version: Option<String>,
    pub hardware_concurrency: Option<u32>,
    pub device_memory: Option<u32>,
    pub max_touch_points: Option<u32>,
    pub has_battery: bool,
    pub has_webcam: bool,
    pub media_devices_spoof_enabled: bool,
    pub storage_quota_bytes: u64,
    pub webgl_vendor: Option<String>,
    pub webgl_renderer: Option<String>,
    pub webgl_limits: Option<WebGlLimitsProfile>,
    pub webgpu_mode: WebGpuSpoofMode,
    pub webgpu_vendor: Option<String>,
    pub webgpu_architecture: Option<String>,
    pub screen: Option<ScreenProfile>,
    pub speech_voices: Vec<SpeechVoiceEntry>,
    pub chrome_major: Option<String>,
    pub chrome_full_version: Option<String>,
    pub challenge_exempt_domains: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_seed_and_rotation_are_valid() {
        let a = Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap();
        let b = Uuid::parse_str("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee").unwrap();
        assert_eq!(deterministic_fingerprint_seed(a), deterministic_fingerprint_seed(a));
        assert_ne!(deterministic_fingerprint_seed(a), deterministic_fingerprint_seed(b));

        let mut env = SpaceEnvironmentSettings::default_for_space(a);
        let orig = env.effective_fp_seed(a);
        let rotated = env.rotate_fp_seed();
        assert_ne!(rotated, 0);
        assert_eq!(env.effective_fp_seed(a), rotated);
        assert_ne!(orig, rotated);
    }

    #[test]
    fn all_presets_satisfy_w3c_and_hardware_coherence_invariants() {
        for p in WindowsDevicePreset::all_presets() {
            assert!(
                matches!(p.device_memory, 2 | 4 | 8),
                "Preset {} violates W3C deviceMemory bucket: {}",
                p.id,
                p.device_memory
            );
            if p.is_windows_11 {
                assert_eq!(p.platform_version, "15.0.0");
                assert_eq!(p.screen.taskbar_height, 48);
            } else {
                assert_eq!(p.platform_version, "10.0.0");
                assert_eq!(p.screen.taskbar_height, 40);
            }
            if p.webgl_vendor.contains("NVIDIA") {
                assert_eq!(p.webgpu_vendor, "nvidia");
            } else if p.webgl_vendor.contains("Intel") {
                assert_eq!(p.webgpu_vendor, "intel");
            } else if p.webgl_vendor.contains("AMD") {
                assert_eq!(p.webgpu_vendor, "amd");
            }
        }
    }

    #[test]
    fn kernel_config_separates_regional_cjk_fonts_and_speech_voices() {
        let id = Uuid::new_v4();
        let mut env = SpaceEnvironmentSettings::default_for_space(id);
        env.is_isolation_enabled = true;
        env.font_isolation_enabled = true;
        env.resolved_proxy_country_code = Some("US".into());
        env.resolved_proxy_timezone = Some("America/New_York".into());

        let us_cfg = env.to_kernel_config(id, true, false);
        assert_eq!(us_cfg.regional_font_pack, "western");
        assert!(!us_cfg.allow_cjk_system_fonts);
        assert!(us_cfg.speech_voices.iter().all(|v| v.lang == "en-US"));

        env.resolved_proxy_country_code = Some("JP".into());
        env.resolved_proxy_timezone = Some("Asia/Tokyo".into());
        let jp_cfg = env.to_kernel_config(id, true, false);
        assert_eq!(jp_cfg.regional_font_pack, "ja-JP");
        assert!(jp_cfg.speech_voices.iter().any(|v| v.lang == "ja-JP"));
        assert!(!jp_cfg.speech_voices.iter().any(|v| v.lang == "zh-CN"));
    }
}
