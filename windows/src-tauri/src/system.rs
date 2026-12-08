//! OS look-and-feel: Windows app theme, high contrast, Windows 11 detection, and
//! the flyout's backdrop (Mica on 11, solid on 10).
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use cub_core::settings::Appearance;
use tauri::WebviewWindow;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemLook {
    /// Windows "app mode" is dark (HKCU …\Themes\Personalize AppsUseLightTheme == 0).
    pub os_dark: bool,
    /// Windows "system mode" (taskbar) is dark (SystemUsesLightTheme == 0).
    pub taskbar_dark: bool,
    pub high_contrast: bool,
    pub win11: bool,
}

pub fn detect() -> SystemLook {
    todo!("wave 2: system")
}

/// Resolve the Appearance setting against the OS.
pub fn resolve_dark(appearance: Appearance, look: &SystemLook) -> bool {
    match appearance {
        Appearance::Dark => true,
        Appearance::Light => false,
        Appearance::System => look.os_dark,
    }
}

/// Apply theme + backdrop to the flyout window (Mica on 11 unless high contrast,
/// else none; the UI paints a solid background in that case).
pub fn apply_window_look(_window: &WebviewWindow, _dark: bool, _look: &SystemLook) {
    todo!("wave 2: system")
}
