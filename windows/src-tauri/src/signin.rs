//! E1: in-app sign-in. Opens a claude.ai login window; when the session cookie
//! appears, captures the full cookie string, saves it and closes the window.
//! Paste stays as the fallback (Google sign-in may refuse embedded browsers).
//!
//! FROZEN CONTRACT (wave 0): `start`.

use tauri::AppHandle;

pub const SIGNIN_LABEL: &str = "signin";

pub fn start(_app: &AppHandle) -> Result<(), String> {
    todo!("wave 3: signin")
}
