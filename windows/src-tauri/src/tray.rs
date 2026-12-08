//! System tray: icon, tooltip, context menu (Open, Refresh, Settings, Quit),
//! left click toggles the flyout.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::AppHandle;

use crate::tray_icon::IconState;

pub const TRAY_ID: &str = "main";

/// Create the tray icon and menu. Menu actions: Open → `flyout::show`,
/// Refresh → `Engine::refresh_all`, Settings → show flyout + `request_focus("settings")`,
/// Quit → `app.exit(0)`. Left click → `flyout::toggle` anchored to the icon rect.
pub fn create(_app: &AppHandle) -> tauri::Result<()> {
    todo!("wave 1: tray")
}

/// Redraw the icon (rendered at the tray's DPI-specific size) and set the tooltip.
pub fn update(_app: &AppHandle, _state: &IconState, _tooltip: &str) {
    todo!("wave 1: tray")
}
