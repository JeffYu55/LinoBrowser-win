pub mod adblock;
pub mod agent;
pub mod agent_server;
pub mod browser_features;
pub mod cli_schema;
pub mod db;
pub mod env;
pub mod ffi;
pub mod importer;
pub mod passwords;
pub mod proxy;
pub mod proxy_sub;
pub mod space_events;
pub mod userscripts;

use std::path::PathBuf;

/// Returns `%LOCALAPPDATA%\Lino` on Windows (or platform equivalent during non-Windows tests).
pub fn app_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Lino");
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".lino-win-dev");
    }
    std::env::temp_dir().join("Lino")
}
