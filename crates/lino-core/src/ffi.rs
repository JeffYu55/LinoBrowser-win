//! C-ABI FFI surface consumed by the C++20 CEF Chrome-Runtime host (`src/host/`).

use std::ffi::{c_void, CStr, CString};
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use crate::adblock::{strip_tracking_params, AdBlockEngine, SpacePrivacySettings};
use crate::agent::AgentSessionStore;
use crate::db::{LinoDatabase, SpaceRecord};
use crate::env::SpaceEnvironmentSettings;
use crate::proxy::SingBoxManager;
use crate::space_events::{SpaceEventBus, SpaceEventPayload};

pub type LinoSpaceEventCallback = extern "C" fn(event_json: *const c_char, user_data: *mut c_void);

struct CoreRuntime {
    adblock: AdBlockEngine,
    sing_box: SingBoxManager,
    sessions: AgentSessionStore,
    event_bus: Arc<SpaceEventBus>,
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
        event_bus: Arc::new(SpaceEventBus::new()),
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

/// Registers a C++ host callback notified immediately on every Space hot-create, hot-update, or hot-delete.
#[no_mangle]
pub unsafe extern "C" fn lino_core_register_space_event_callback(
    callback: LinoSpaceEventCallback,
    user_data: *mut c_void,
) -> bool {
    let Some(rt) = RUNTIME.get() else {
        return false;
    };
    let ud_addr = user_data as usize;
    rt.event_bus.subscribe(move |event| {
        if let Ok(json_str) = serde_json::to_string(event) {
            if let Ok(cstr) = CString::new(json_str) {
                callback(cstr.as_ptr(), ud_addr as *mut c_void);
            }
        }
    });
    true
}

/// Hot-creates a Space in SQLite, computes its 14-dim kernel config, broadcasts `Created` on SpaceEventBus,
/// and returns the JSON payload immediately without requiring browser restart.
#[no_mangle]
pub unsafe extern "C" fn lino_core_create_space_json(
    name: *const c_char,
    emoji: *const c_char,
    is_ephemeral: bool,
    device_preset_id: *const c_char,
) -> *mut c_char {
    let Some(rt) = RUNTIME.get() else {
        return std::ptr::null_mut();
    };
    let Ok(db) = LinoDatabase::open(&rt.db_path) else {
        return std::ptr::null_mut();
    };
    let id = Uuid::new_v4();
    let now = Utc::now();
    let mut env = SpaceEnvironmentSettings::default_for_space(id);
    env.is_isolation_enabled = true;
    env.is_ephemeral = is_ephemeral;
    if let Some(pid) = from_c_str(device_preset_id) {
        if !pid.is_empty() {
            env.device_preset_id = pid.to_string();
        }
    }
    let record = SpaceRecord {
        id,
        name: from_c_str(name).unwrap_or("New Space").to_string(),
        emoji: from_c_str(emoji)
            .filter(|s| !s.is_empty())
            .unwrap_or(if is_ephemeral { "🕶️" } else { "🌐" })
            .to_string(),
        is_ephemeral,
        created_at: now,
        last_accessed_at: now,
        env_settings: env,
        privacy_settings: SpacePrivacySettings::default(),
    };
    if db.upsert_space(&record).is_err() {
        return std::ptr::null_mut();
    }
    let kcfg = record.env_settings.to_kernel_config(id, true, false);
    let ev = rt.event_bus.publish(SpaceEventPayload::Created {
        space: record,
        kernel_config: kcfg,
        proxy_pref: json!({ "mode": "system" }),
    });
    to_c_string(serde_json::to_string(&ev).unwrap_or_else(|_| "{}".into()))
}

/// Hot-deletes a Space: stops its sing-box sidecar, revokes AI Agent leases, deletes SQLite records,
/// and broadcasts `Deleted` so C++ Host closes tabs, evicts KernelConfigRegistry & purges UserDataFolder.
#[no_mangle]
pub unsafe extern "C" fn lino_core_delete_space(
    space_uuid: *const c_char,
    purge_profile_dir: bool,
) -> bool {
    let Some(rt) = RUNTIME.get() else {
        return false;
    };
    let Some(uuid_str) = from_c_str(space_uuid) else {
        return false;
    };
    let Ok(id) = Uuid::parse_str(uuid_str) else {
        return false;
    };
    rt.sing_box.stop_instance(id);
    let released_tabs = rt.sessions.on_space_deleted(id);
    let mut is_ephemeral = false;
    if let Ok(db) = LinoDatabase::open(&rt.db_path) {
        if let Some(sp) = db.list_spaces().unwrap_or_default().into_iter().find(|s| s.id == id) {
            is_ephemeral = sp.is_ephemeral;
        }
        let _ = db.delete_space(id);
    }
    rt.event_bus.publish(SpaceEventPayload::Deleted {
        space_id: id,
        is_ephemeral,
        purge_profile_dir,
        released_agent_tabs: released_tabs,
    });
    true
}

#[no_mangle]
pub extern "C" fn lino_core_list_spaces_json() -> *mut c_char {
    let Some(rt) = RUNTIME.get() else {
        return to_c_string("[]".into());
    };
    let Ok(db) = LinoDatabase::open(&rt.db_path) else {
        return to_c_string("[]".into());
    };
    let spaces = db.list_spaces().unwrap_or_default();
    to_c_string(serde_json::to_string(&spaces).unwrap_or_else(|_| "[]".into()))
}

#[no_mangle]
pub unsafe extern "C" fn lino_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}
