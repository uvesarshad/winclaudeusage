//! Windows toast notifications (WinRT) with click-through.
//! Toasts need an app identity: the installer's Start-menu shortcut carries the
//! AppUserModelID (= bundle identifier). In dev builds toasts may not show (R5).
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//!
//! Identity: release builds post under [`AUMID`]. Windows only shows toasts for an
//! AUMID that a Start-menu shortcut registers, so **the NSIS installer's Start-menu
//! shortcut must carry `System.AppUserModel.ID = AUMID`** (Tauri's NSIS template does
//! this from `identifier`; keep the two equal). Debug builds are not installed, so
//! they borrow PowerShell's registered app id instead; the toast then shows
//! "Windows PowerShell" as its source, which is fine for development.

use cub_core::status::Toast;
use log::{debug, warn};
use tauri::AppHandle;
use tauri_winrt_notification::{Sound, Toast as WinToast};

use crate::engine::Engine;
use crate::flyout;

/// AppUserModelID; must equal `identifier` in tauri.conf.json.
pub const AUMID: &str = "io.github.claudeusagebar.windows";

/// The app id toasts are posted under in this build (see module docs).
fn app_id() -> &'static str {
    if cfg!(debug_assertions) {
        WinToast::POWERSHELL_APP_ID
    } else {
        AUMID
    }
}

/// Show `toast`. Clicking it opens the flyout and, when `section` is given,
/// focuses that section ("usage" | "status" | "banner" | "cookie" | "settings")
/// via `Engine::request_focus`. Failures are logged, never panic.
pub fn show(app: &AppHandle, toast: &Toast, section: Option<&str>) {
    let handle = app.clone();
    let section = section.map(str::to_owned);
    // The activation callback runs on a WinRT thread pool thread; `flyout::show`
    // and `request_focus` are safe to call from there (they marshal as needed).
    let on_click = move |_action: Option<String>| {
        flyout::show(&handle, None);
        if let Some(s) = section.as_deref() {
            Engine::get(&handle).request_focus(s);
        }
        Ok(())
    };
    let win = WinToast::new(app_id())
        .title(&toast.title)
        .text1(&toast.body)
        .sound(Some(Sound::Default))
        .on_activated(on_click);
    // Guard against a panic inside the WinRT wrapper taking the caller down.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| win.show())) {
        Ok(Ok(())) => debug!("toast shown: {}", toast.title),
        Ok(Err(e)) => warn!("toast failed ({}): {e}", app_id()),
        Err(_) => warn!("toast panicked ({})", app_id()),
    }
}
