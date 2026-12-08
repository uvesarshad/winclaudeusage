//! System tray: icon, tooltip, context menu (Open, Refresh, Settings, Quit),
//! left click toggles the flyout.
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//!
//! The icon is rendered at the notification area's real pixel size
//! (`SM_CXSMICON` at the system DPI) so Windows never rescales it. `update` has no
//! taskbar-theme argument, so the taskbar's light/dark mode is read from the
//! registry here on every redraw (the engine already redraws on theme changes).

use log::warn;
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Rect};

use crate::engine::Engine;
use crate::flyout::{self, PxRect};
use crate::tray_icon::{self, IconState};

pub const TRAY_ID: &str = "main";

const MENU_OPEN: &str = "tray-open";
const MENU_REFRESH: &str = "tray-refresh";
const MENU_SETTINGS: &str = "tray-settings";
const MENU_QUIT: &str = "tray-quit";

/// Windows truncates tray tooltips at 128 UTF-16 units (incl. the terminator).
const TOOLTIP_MAX_UTF16: usize = 127;

/// Create the tray icon and menu. Menu actions: Open → `flyout::show`,
/// Refresh → `Engine::refresh_all`, Settings → show flyout + `request_focus("settings")`,
/// Quit → `app.exit(0)`. Left click → `flyout::toggle` anchored to the icon rect.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Open", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, MENU_REFRESH, "Refresh", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "Settings", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit ClaudeUsageBar", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &refresh, &settings, &sep, &quit])?;

    let size = icon_size();
    let rgba = tray_icon::render(&IconState::NoCookie, size, taskbar_is_dark());

    TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("ClaudeUsageBar")
        .icon(Image::new_owned(rgba, size, size))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                rect,
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                flyout::toggle(tray.app_handle(), Some(to_px_rect(&rect)));
            }
        })
        .build(app)?;
    Ok(())
}

fn on_menu(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_OPEN => flyout::show(app, None),
        MENU_REFRESH => Engine::get(app).refresh_all(),
        MENU_SETTINGS => {
            flyout::show(app, None);
            Engine::get(app).request_focus("settings");
        }
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

/// Redraw the icon (rendered at the tray's DPI-specific size) and set the tooltip.
pub fn update(app: &AppHandle, state: &IconState, tooltip: &str) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        warn!("tray update: no tray icon '{TRAY_ID}'");
        return;
    };
    let size = icon_size();
    let rgba = tray_icon::render(state, size, taskbar_is_dark());
    if let Err(e) = tray.set_icon(Some(Image::new_owned(rgba, size, size))) {
        warn!("tray set_icon failed: {e}");
    }
    if let Err(e) = tray.set_tooltip(Some(clip_tooltip(tooltip))) {
        warn!("tray set_tooltip failed: {e}");
    }
}

/// Tray icon rect → physical pixels. Windows reports it physical already; a
/// logical rect is scaled by the system DPI.
fn to_px_rect(rect: &Rect) -> PxRect {
    let scale = system_dpi() as f64 / 96.0;
    let pos = rect.position.to_physical::<i32>(scale);
    let size = rect.size.to_physical::<u32>(scale);
    PxRect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    }
}

fn clip_tooltip(s: &str) -> String {
    let mut out = String::new();
    let mut units = 0;
    for ch in s.chars() {
        units += ch.len_utf16();
        if units > TOOLTIP_MAX_UTF16 {
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(windows)]
fn system_dpi() -> u32 {
    // SAFETY: plain query, no pointers.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
    if dpi == 0 {
        96
    } else {
        dpi
    }
}

#[cfg(not(windows))]
fn system_dpi() -> u32 {
    96
}

/// Small-icon size at the system DPI: 16 @100 %, 20 @125 %, 24 @150 %, 32 @200 %.
fn icon_size() -> u32 {
    let dpi = system_dpi();
    #[cfg(windows)]
    {
        use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
        use windows::Win32::UI::WindowsAndMessaging::SM_CXSMICON;
        // SAFETY: plain query, no pointers.
        let px = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
        if px > 0 {
            return px as u32;
        }
    }
    (16 * dpi).div_ceil(96).max(16)
}

/// Taskbar ("system") theme: HKCU\…\Themes\Personalize `SystemUsesLightTheme` == 0.
/// Missing value (Windows 10 before 1903) means the classic dark taskbar.
#[cfg(windows)]
fn taskbar_is_dark() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut value: u32 = 0;
    let mut len = std::mem::size_of::<u32>() as u32;
    // SAFETY: `value`/`len` are valid for the DWORD the flags restrict us to.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut len),
        )
    };
    if rc.is_err() {
        return true;
    }
    value == 0
}

#[cfg(not(windows))]
fn taskbar_is_dark() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltip_is_clipped_to_windows_limit() {
        let long = "x".repeat(300);
        assert_eq!(clip_tooltip(&long).len(), TOOLTIP_MAX_UTF16);
        assert_eq!(clip_tooltip("short"), "short");
        // Surrogate pairs count double and are never split.
        let emoji = "\u{1F600}".repeat(100);
        let c = clip_tooltip(&emoji);
        assert_eq!(c.chars().count(), 63);
    }
}
