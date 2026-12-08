//! Start with Windows via per-user autostart (HKCU Run key, tauri-plugin-autostart).
//! The UI shows the real OS state, never a stored flag.
//!
//! The plugin is registered in `lib.rs` with the `--autostart` launch argument, so a
//! sign-in launch can stay quiet. Its `is_enabled` also honours the Task Manager
//! "Startup apps" switch (StartupApproved), so a user who disables us there sees the
//! toggle off.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Whether Windows will start the app at sign-in, read from the OS on every call.
/// Any error reading the registry is logged and reported as off.
pub fn is_enabled(app: &AppHandle) -> bool {
    match app.autolaunch().is_enabled() {
        Ok(on) => on,
        Err(e) => {
            log::warn!("autostart: could not read state: {e}");
            false
        }
    }
}

/// Turn Start with Windows on or off. The error is user-facing.
pub fn set(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let res = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    res.map_err(|e| {
        log::warn!("autostart: could not set enabled={enabled}: {e}");
        if enabled {
            format!("Couldn't turn on Start with Windows: {e}")
        } else {
            format!("Couldn't turn off Start with Windows: {e}")
        }
    })
}
