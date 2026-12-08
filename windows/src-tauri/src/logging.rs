//! Rolling log file in %LOCALAPPDATA%\<identifier>\logs (tauri-plugin-log).
//! Never log the cookie or full response bodies; use `redact` on anything that
//! might contain one.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::plugin::TauriPlugin;
use tauri::Wry;

/// The configured log plugin (file target with rotation, plus stdout in debug).
pub fn plugin() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new().build()
}

/// Mask anything that looks like a cookie/session value in `s`.
pub fn redact(s: &str) -> String {
    s.to_string()
}
