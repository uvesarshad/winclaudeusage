//! Auto-updater on the fork's GitHub Releases (tauri-plugin-updater, signed).
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::AppHandle;

/// Check the release endpoint; `true` when a signed update newer than this build
/// exists (sets `update_install.can_install` via the engine).
pub async fn check(_app: &AppHandle) -> bool {
    todo!("wave 2: updater")
}

/// Download + install the update found by `check`, reporting progress to the
/// engine, then restart. Errors are reported in `update_install.error`.
pub async fn install(_app: &AppHandle) -> Result<(), String> {
    todo!("wave 2: updater")
}
