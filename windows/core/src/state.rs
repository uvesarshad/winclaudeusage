//! `AppState`: the single snapshot the UI renders. Rust owns it; the UI receives it
//! on every change via the `state-changed` event and holds no business logic.
//!
//! FROZEN CONTRACT (wave 0). Mirrored by hand in `windows/src/lib/types.ts`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::feed::BannerView;
use crate::model::UsageSnapshot;
use crate::settings::Settings;
use crate::status::StatusView;

/// Event name the backend emits with a full `AppState` payload.
pub const STATE_EVENT: &str = "state-changed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AuthStatus {
    /// No cookie saved.
    #[default]
    NoCookie,
    /// Cookie saved; last usage fetch succeeded, or none attempted yet.
    Ok,
    /// Last usage fetch returned 401/403.
    Expired,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookieView {
    pub present: bool,
    /// First 20 characters + "..." (macOS behaviour); never more.
    pub masked: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchView {
    pub loading: bool,
    /// The orange error line ("Session cookie not set", "Cookie expired — paste a new one",
    /// "Network error", "HTTP 500", …). `None` when the last fetch was good.
    pub error: Option<String>,
    /// Neutral progress/result line ("Cookie saved, fetching...", "Connected").
    pub info: Option<String>,
    pub last_success: Option<DateTime<Utc>>,
    /// True when showing data from before a failed fetch (network error).
    pub stale: bool,
    pub consecutive_failures: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInstallView {
    /// The auto-updater found a signed update for this build.
    pub can_install: bool,
    pub installing: bool,
    /// 0.0–1.0 while downloading.
    pub progress: Option<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemView {
    /// Real per-user autostart state, read from the OS.
    pub autostart: bool,
    pub hotkey_registered: bool,
    /// e.g. "Ctrl+Alt+U is already used by another app. Pick another shortcut."
    pub hotkey_error: Option<String>,
    /// Resolved theme after applying the Appearance setting.
    pub dark: bool,
    pub high_contrast: bool,
    /// Windows 11 (Mica available) vs Windows 10.
    pub win11: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiView {
    /// First-run tip about pinning the tray icon (until dismissed).
    pub show_pin_tip: bool,
    /// Open the cookie panel (first run without a cookie, or cookie expired).
    pub open_cookie_panel: bool,
    /// Section to scroll to/expand: "usage" | "status" | "settings" | "banner" | "cookie".
    pub focus_section: Option<String>,
    /// Bumped every time a focus request is made, so the same section can be re-focused.
    pub focus_seq: u64,
}

/// E2: one point of the local usage history (headline percent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    pub at: DateTime<Utc>,
    pub session: Option<i64>,
    pub weekly: i64,
}

/// E6: a saved account as shown in the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub label: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub app_version: String,
    pub cookie: CookieView,
    pub auth: AuthStatus,
    /// `None` until the first successful usage fetch (welcome state).
    pub usage: Option<UsageSnapshot>,
    pub fetch: FetchView,
    /// `None` until the first successful status fetch.
    pub status: Option<StatusView>,
    pub banner: Option<BannerView>,
    pub update_install: UpdateInstallView,
    pub settings: Settings,
    pub system: SystemView,
    pub ui: UiView,
    pub history: Vec<HistoryPoint>,
    pub accounts: Vec<AccountView>,
}

/// First 20 chars + "..." (char-safe).
pub fn mask_cookie(cookie: &str) -> String {
    let prefix: String = cookie.chars().take(20).collect();
    format!("{prefix}...")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_is_short() {
        assert_eq!(
            mask_cookie("anthropic-device-id=abcdef0123"),
            "anthropic-device-id=..."
        );
        assert_eq!(mask_cookie("abc"), "abc...");
    }

    #[test]
    fn serializes_camel_case() {
        let s = serde_json::to_value(AppState::default()).unwrap();
        assert!(s.get("appVersion").is_some());
        assert_eq!(s["auth"], "noCookie");
        assert!(s["settings"].get("resetTimeStyle").is_some());
    }
}
