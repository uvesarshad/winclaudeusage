//! Windows toast notifications (WinRT) with click-through.
//! Toasts need an app identity: the installer's Start-menu shortcut carries the
//! AppUserModelID (= bundle identifier). In dev builds toasts may not show (R5).
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use cub_core::status::Toast;
use tauri::AppHandle;

/// AppUserModelID; must equal `identifier` in tauri.conf.json.
pub const AUMID: &str = "io.github.claudeusagebar.windows";

/// Show `toast`. Clicking it opens the flyout and, when `section` is given,
/// focuses that section ("usage" | "status" | "banner" | "cookie" | "settings")
/// via `Engine::request_focus`. Failures are logged, never panic.
pub fn show(_app: &AppHandle, _toast: &Toast, _section: Option<&str>) {
    todo!("wave 1: notify")
}
