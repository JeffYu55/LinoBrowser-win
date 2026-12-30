//! C-ABI FFI surface consumed by the C++20 CEF Chrome-Runtime host (`src/host/`).

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::OnceLock;

use uuid::Uuid;

use crate::adblock::{strip_tracking_params, AdBlockEngine, SpacePrivacySettings};
use crate::agent::AgentSessionStore;
use crate::db::LinoDatabase;
use crate::env::SpaceEnvironmentSettings;
use crate::proxy::SingBoxManager;

struct CoreRuntime {
    adblock: AdBlockEngine,
    sing_box: SingBoxManager,
    sessions: AgentSessionStore,
    db_path: PathBuf,
}

static RUNTIME: OnceLock<CoreRuntime> = OnceLock::new();

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new("").unwrap())
        .into_raw()
}

unsafe fn from_c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_init(
    resources_dir: *const c_char,
    data_dir: *const c_char,
) -> bool {
    let Some(res) = from_c_str(resources_dir) else {
        return false;
    };
    let Some(data) = from_c_str(data_dir) else {
        return false;
    };

    let res_path = PathBuf::from(res);
    let data_path = PathBuf::from(data);
    let db_path = data_path.join("lino.db");

    if LinoDatabase::open(&db_path).is_err() {
        return false;
    }

    let _ = RUNTIME.set(CoreRuntime {
        adblock: AdBlockEngine::new(res_path.join("adblock")),
        sing_box: SingBoxManager::new(
            res_path.join("bin").join("sing-box.exe"),
            data_path.join("runtime"),
        ),
        sessions: AgentSessionStore::new(),
        db_path,
    });
    true
}

#[no_mangle]
pub extern "C" fn lino_core_shutdown() {
    if let Some(rt) = RUNTIME.get() {
        rt.sing_box.stop_all();
    }
}

/// Computes the C++ patched Chromium/CEF Space kernel config JSON for a given Space UUID and settings JSON.
#[no_mangle]
pub unsafe extern "C" fn lino_core_build_kernel_config_json(
    space_uuid: *const c_char,
    env_settings_json: *const c_char,
    enable_gpc: bool,
    block_fingerprinting: bool,
) -> *mut c_char {
    let Some(uuid_str) = from_c_str(space_uuid) else {
        return std::ptr::null_mut();
    };
    let Ok(id) = Uuid::parse_str(uuid_str) else {
        return std::ptr::null_mut();
    };
    let settings: SpaceEnvironmentSettings = from_c_str(env_settings_json)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| SpaceEnvironmentSettings::default_for_space(id));

    let kernel_cfg = settings.to_kernel_config(id, enable_gpc, block_fingerprinting);
    match serde_json::to_string(&kernel_cfg) {
        Ok(json) => to_c_string(json),
        Err(_) => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_should_block_url(
    request_url: *const c_char,
    source_url: *const c_char,
    resource_type: *const c_char,
    privacy_settings_json: *const c_char,
) -> bool {
    let Some(rt) = RUNTIME.get() else {
        return false;
    };
    let (Some(req), Some(src), Some(rtype)) = (
        from_c_str(request_url),
        from_c_str(source_url),
        from_c_str(resource_type),
    ) else {
        return false;
    };
    let privacy: SpacePrivacySettings = from_c_str(privacy_settings_json)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();

    rt.adblock.should_block(req, src, rtype, &privacy)
}

/// Returns newly allocated sanitized URL string if tracking parameters were stripped, or null if unchanged.
#[no_mangle]
pub unsafe extern "C" fn lino_core_sanitize_url(raw_url: *const c_char) -> *mut c_char {
    let Some(url_str) = from_c_str(raw_url) else {
        return std::ptr::null_mut();
    };
    match strip_tracking_params(url_str) {
        Some(cleaned) => to_c_string(cleaned),
        None => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_ensure_space_proxy_json(
    space_uuid: *const c_char,
    env_settings_json: *const c_char,
) -> *mut c_char {
    let Some(rt) = RUNTIME.get() else {
        return std::ptr::null_mut();
    };
    let Some(uuid_str) = from_c_str(space_uuid) else {
        return std::ptr::null_mut();
    };
    let Ok(id) = Uuid::parse_str(uuid_str) else {
        return std::ptr::null_mut();
    };
    let settings: SpaceEnvironmentSettings = from_c_str(env_settings_json)
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_else(|| SpaceEnvironmentSettings::default_for_space(id));

    let state = rt.sing_box.ensure_space_proxy(
        id,
        &settings.proxy_binding,
        &[],
        &[],
        true,
        &[],
    );
    to_c_string(state.to_chromium_proxy_pref().to_string())
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_parse_proxy_subscription_json(raw_payload: *const c_char) -> *mut c_char {
    let Some(raw) = from_c_str(raw_payload) else {
        return to_c_string("[]".into());
    };
    let nodes = crate::proxy_sub::parse_subscription_payload(raw);
    to_c_string(serde_json::to_string(&nodes).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_parse_userscript_meta_json(source: *const c_char) -> *mut c_char {
    let Some(src) = from_c_str(source) else {
        return std::ptr::null_mut();
    };
    if !crate::userscripts::has_userscript_header(src) {
        return std::ptr::null_mut();
    }
    let meta = crate::userscripts::parse_metadata(src, "Untitled Userscript");
    to_c_string(serde_json::to_string(&meta).unwrap_or_else(|_| "{}".into()))
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_import_bookmarks_html_json(html: *const c_char) -> *mut c_char {
    let Some(raw) = from_c_str(html) else {
        return to_c_string("[]".into());
    };
    let items = crate::importer::parse_netscape_bookmarks_html(raw);
    to_c_string(serde_json::to_string(&items).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_import_passwords_csv_json(csv_text: *const c_char) -> *mut c_char {
    let Some(raw) = from_c_str(csv_text) else {
        return to_c_string("[]".into());
    };
    match crate::passwords::PasswordCsvCodec::parse(raw, None) {
        Ok(creds) => to_c_string(serde_json::to_string(&creds).unwrap_or_else(|_| "[]".into())),
        Err(_) => to_c_string("[]".into()),
    }
}

#[no_mangle]
pub extern "C" fn lino_core_rotate_fp_seed() -> u32 {
    crate::env::generate_rotated_fingerprint_seed()
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}
