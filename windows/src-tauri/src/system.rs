//! OS look-and-feel: Windows app theme, high contrast, Windows 11 detection, and
//! the flyout's backdrop (Mica on 11, solid on 10).
//!
//! Everything here is best-effort: a failed read falls back to the light, non-high-
//! contrast, Windows 10 look, and failures are logged, never panicked on.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use cub_core::settings::Appearance;
use tauri::window::{Effect, EffectState, EffectsBuilder};
use tauri::{Theme, WebviewWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SystemLook {
    /// Windows "app mode" is dark (HKCU …\Themes\Personalize AppsUseLightTheme == 0).
    pub os_dark: bool,
    /// Windows "system mode" (taskbar) is dark (SystemUsesLightTheme == 0).
    pub taskbar_dark: bool,
    pub high_contrast: bool,
    pub win11: bool,
}

const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const NT_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
/// First Windows 11 build.
const WIN11_FIRST_BUILD: u32 = 22000;

pub fn detect() -> SystemLook {
    SystemLook {
        os_dark: dark_from_light_flag(reg::hkcu_dword(PERSONALIZE_KEY, "AppsUseLightTheme")),
        taskbar_dark: dark_from_light_flag(reg::hkcu_dword(
            PERSONALIZE_KEY,
            "SystemUsesLightTheme",
        )),
        high_contrast: high_contrast_on(),
        win11: is_win11_build(reg::hklm_string(NT_VERSION_KEY, "CurrentBuildNumber").as_deref()),
    }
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
pub fn apply_window_look(window: &WebviewWindow, dark: bool, look: &SystemLook) {
    let theme = if dark { Theme::Dark } else { Theme::Light };
    if let Err(e) = window.set_theme(Some(theme)) {
        log::warn!("system: set_theme({theme:?}) failed: {e}");
    }

    let result = match backdrop_for(dark, look) {
        Some(effect) => window.set_effects(
            EffectsBuilder::new()
                .effect(effect)
                .state(EffectState::Active)
                .build(),
        ),
        None => window.set_effects(None),
    };
    if let Err(e) = result {
        log::warn!("system: set_effects failed: {e}");
    }
}

/// The Mica variant for this look, or `None` for a solid (UI-painted) background.
/// Mica needs Windows 11 and is dropped in high contrast, where the system colours
/// must show through untouched.
fn backdrop_for(dark: bool, look: &SystemLook) -> Option<Effect> {
    if !look.win11 || look.high_contrast {
        return None;
    }
    Some(if dark {
        Effect::MicaDark
    } else {
        Effect::MicaLight
    })
}

/// `*UsesLightTheme` DWORDs: 0 means dark; missing or any other value means light.
fn dark_from_light_flag(value: Option<u32>) -> bool {
    value == Some(0)
}

/// `CurrentBuildNumber` is a REG_SZ such as "22631".
fn is_win11_build(build: Option<&str>) -> bool {
    build
        .and_then(|b| b.trim().parse::<u32>().ok())
        .is_some_and(|n| n >= WIN11_FIRST_BUILD)
}

fn high_contrast_on() -> bool {
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    };

    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: `hc` is a properly sized HIGHCONTRASTW that outlives the call.
    let res = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some(&mut hc as *mut HIGHCONTRASTW as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    match res {
        Ok(()) => hc.dwFlags.0 & HCF_HIGHCONTRASTON.0 != 0,
        Err(e) => {
            log::warn!("system: SPI_GETHIGHCONTRAST failed: {e}");
            false
        }
    }
}

/// Small typed registry readers. `None` for a missing key/value or any error;
/// only unexpected errors are logged (a missing value is normal).
mod reg {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };

    pub fn hkcu_dword(subkey: &str, value: &str) -> Option<u32> {
        dword(HKEY_CURRENT_USER, subkey, value)
    }

    pub fn hklm_string(subkey: &str, value: &str) -> Option<String> {
        string(HKEY_LOCAL_MACHINE, subkey, value)
    }

    fn check(err: WIN32_ERROR, subkey: &str, value: &str) -> Option<()> {
        if err == ERROR_SUCCESS {
            Some(())
        } else {
            if err != ERROR_FILE_NOT_FOUND {
                log::warn!("system: reading {subkey}\\{value} failed: {err:?}");
            }
            None
        }
    }

    fn dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
        let (k, v) = (HSTRING::from(subkey), HSTRING::from(value));
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: the output buffer is a u32 and `size` says so.
        let err = unsafe {
            RegGetValueW(
                root,
                PCWSTR(k.as_ptr()),
                PCWSTR(v.as_ptr()),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut data as *mut u32 as *mut core::ffi::c_void),
                Some(&mut size),
            )
        };
        check(err, subkey, value).map(|()| data)
    }

    fn string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
        let (k, v) = (HSTRING::from(subkey), HSTRING::from(value));
        // First call: size in bytes, including the terminating NUL.
        let mut size: u32 = 0;
        // SAFETY: a null data pointer asks only for the size.
        let err = unsafe {
            RegGetValueW(
                root,
                PCWSTR(k.as_ptr()),
                PCWSTR(v.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                None,
                Some(&mut size),
            )
        };
        check(err, subkey, value)?;
        let mut buf = vec![0u16; (size as usize).div_ceil(2).max(1)];
        let mut size = (buf.len() * 2) as u32;
        // SAFETY: `buf` holds `size` bytes.
        let err = unsafe {
            RegGetValueW(
                root,
                PCWSTR(k.as_ptr()),
                PCWSTR(v.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut core::ffi::c_void),
                Some(&mut size),
            )
        };
        check(err, subkey, value)?;
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(os_dark: bool, high_contrast: bool, win11: bool) -> SystemLook {
        SystemLook {
            os_dark,
            taskbar_dark: false,
            high_contrast,
            win11,
        }
    }

    #[test]
    fn light_flag_zero_means_dark_and_missing_means_light() {
        assert!(dark_from_light_flag(Some(0)));
        assert!(!dark_from_light_flag(Some(1)));
        assert!(!dark_from_light_flag(None));
    }

    #[test]
    fn win11_from_build_number() {
        assert!(is_win11_build(Some("22000")));
        assert!(is_win11_build(Some("26100")));
        assert!(is_win11_build(Some(" 22631 ")));
        assert!(!is_win11_build(Some("19045")));
        assert!(!is_win11_build(Some("21999")));
        assert!(!is_win11_build(Some("")));
        assert!(!is_win11_build(Some("abc")));
        assert!(!is_win11_build(None));
    }

    #[test]
    fn resolve_dark_follows_setting_then_os() {
        let dark_os = look(true, false, true);
        let light_os = look(false, false, true);
        assert!(resolve_dark(Appearance::System, &dark_os));
        assert!(!resolve_dark(Appearance::System, &light_os));
        assert!(resolve_dark(Appearance::Dark, &light_os));
        assert!(!resolve_dark(Appearance::Light, &dark_os));
    }

    #[test]
    fn backdrop_is_mica_only_on_win11_without_high_contrast() {
        assert_eq!(
            backdrop_for(true, &look(true, false, true)),
            Some(Effect::MicaDark)
        );
        assert_eq!(
            backdrop_for(false, &look(true, false, true)),
            Some(Effect::MicaLight)
        );
        assert_eq!(backdrop_for(true, &look(true, true, true)), None);
        assert_eq!(backdrop_for(true, &look(true, false, false)), None);
        assert_eq!(backdrop_for(false, &look(false, true, false)), None);
    }

    #[test]
    fn detect_does_not_panic() {
        let _ = detect();
    }
}
