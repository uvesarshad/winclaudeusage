//! Start with Windows via per-user autostart (HKCU Run key, tauri-plugin-autostart).
//! The UI shows the real OS state, never a stored flag.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::AppHandle;

pub fn is_enabled(_app: &AppHandle) -> bool {
    todo!("wave 2: autostart")
}

pub fn set(_app: &AppHandle, _enabled: bool) -> Result<(), String> {
    todo!("wave 2: autostart")
}
