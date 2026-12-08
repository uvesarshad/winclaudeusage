//! Global hotkey (plan §7.6, R7): default Ctrl+Alt+U, rebindable, can be off.
//!
//! FROZEN CONTRACT (wave 0): `apply`.

use tauri::AppHandle;

/// Unregister any previous shortcut, then register `accel` (when `enabled`) so that
/// pressing it toggles the flyout. Returns a user-facing error such as
/// "Ctrl+Alt+U is already used by another app. Pick another shortcut." when the
/// combo is taken or invalid. `Ok(false)` when disabled, `Ok(true)` when registered.
pub fn apply(_app: &AppHandle, _enabled: bool, _accel: &str) -> Result<bool, String> {
    todo!("wave 2: hotkey")
}
