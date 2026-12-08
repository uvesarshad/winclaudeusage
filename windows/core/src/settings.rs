//! User settings and internal persisted state (pure data; file IO lives in the app crate).
//!
//! FROZEN CONTRACT (wave 0). `Settings` is mirrored in `windows/src/lib/types.ts`.
//! Every field has a serde default so older/partial files load cleanly.

use serde::{Deserialize, Serialize};

pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+U";
pub const DEFAULT_THRESHOLDS: [i64; 4] = [25, 50, 75, 90];
/// Windows-only feed; must never point at the macOS feed. Overridable in settings.json.
/// Points at the fork once it exists (see docs/windows/RELEASING.md).
pub const DEFAULT_FEED_URL: &str =
    "https://raw.githubusercontent.com/uvesarshad/winclaudeusage/main/windows/feed/latest.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ResetTimeStyle {
    #[default]
    Countdown,
    Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Appearance {
    #[default]
    System,
    Dark,
    Light,
}

/// User-facing preferences (`%APPDATA%\ClaudeUsageBar\settings.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub usage_alerts: bool,
    pub status_alerts: bool,
    pub shortcut_enabled: bool,
    /// Accelerator string, e.g. "Ctrl+Alt+U" (tauri global-shortcut syntax).
    pub shortcut: String,
    pub pace_marker: bool,
    pub reset_time_style: ResetTimeStyle,
    pub appearance: Appearance,
    /// `None` until the first real status fetch seeds it (all but Government).
    pub tracked_component_ids: Option<Vec<String>>,
    /// Usage alert thresholds, ascending. Default 25/50/75/90 (E3: customisable).
    pub alert_thresholds: Vec<i64>,
    /// E3: also alert on weekly Sonnet, weekly Fable and extra-usage spend.
    pub per_limit_alerts: bool,
    pub feed_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            usage_alerts: true,
            status_alerts: true,
            shortcut_enabled: true,
            shortcut: DEFAULT_SHORTCUT.to_string(),
            pace_marker: false,
            reset_time_style: ResetTimeStyle::Countdown,
            appearance: Appearance::System,
            tracked_component_ids: None,
            alert_thresholds: DEFAULT_THRESHOLDS.to_vec(),
            per_limit_alerts: false,
            feed_url: DEFAULT_FEED_URL.to_string(),
        }
    }
}

/// A partial settings update sent by the UI (`set_setting` command).
/// `start_with_windows` is not stored: it is applied to the OS directly.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub usage_alerts: Option<bool>,
    pub status_alerts: Option<bool>,
    pub shortcut_enabled: Option<bool>,
    pub shortcut: Option<String>,
    pub pace_marker: Option<bool>,
    pub reset_time_style: Option<ResetTimeStyle>,
    pub appearance: Option<Appearance>,
    pub tracked_component_ids: Option<Vec<String>>,
    pub alert_thresholds: Option<Vec<i64>>,
    pub per_limit_alerts: Option<bool>,
    pub start_with_windows: Option<bool>,
}

impl Settings {
    /// Apply every `Some` field of `patch` (except `start_with_windows`).
    /// Thresholds are sanitised: clamped to 1..=100, sorted, deduplicated;
    /// an empty list falls back to the defaults.
    pub fn apply(&mut self, patch: &SettingsPatch) {
        if let Some(v) = patch.usage_alerts {
            self.usage_alerts = v;
        }
        if let Some(v) = patch.status_alerts {
            self.status_alerts = v;
        }
        if let Some(v) = patch.shortcut_enabled {
            self.shortcut_enabled = v;
        }
        if let Some(v) = &patch.shortcut {
            self.shortcut = v.clone();
        }
        if let Some(v) = patch.pace_marker {
            self.pace_marker = v;
        }
        if let Some(v) = patch.reset_time_style {
            self.reset_time_style = v;
        }
        if let Some(v) = patch.appearance {
            self.appearance = v;
        }
        if let Some(v) = &patch.tracked_component_ids {
            self.tracked_component_ids = Some(v.clone());
        }
        if let Some(v) = &patch.alert_thresholds {
            self.alert_thresholds = sanitize_thresholds(v);
        }
        if let Some(v) = patch.per_limit_alerts {
            self.per_limit_alerts = v;
        }
    }
}

pub fn sanitize_thresholds(raw: &[i64]) -> Vec<i64> {
    let mut v: Vec<i64> = raw
        .iter()
        .copied()
        .filter(|t| (1..=100).contains(t))
        .collect();
    v.sort_unstable();
    v.dedup();
    if v.is_empty() {
        DEFAULT_THRESHOLDS.to_vec()
    } else {
        v
    }
}

/// Feed bookkeeping, one field per macOS UserDefaults key.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FeedPersist {
    pub update_seen_version: Option<String>,
    pub update_seen_at: f64,
    pub message_seen_id: Option<String>,
    pub message_seen_at: f64,
    pub last_notified_update_version: Option<String>,
    pub last_shown_message_id: Option<String>,
    pub dismissed_message_id: Option<String>,
    pub dismissed_update_version: Option<String>,
}

/// Internal state that must survive restarts (`%APPDATA%\ClaudeUsageBar\state.json`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Persisted {
    /// Headline-limit alert bookkeeping (macOS `last_notified_threshold`).
    pub last_notified_threshold: i64,
    /// E3 per-limit bookkeeping: keys "sonnet", "fable", "extra".
    pub per_limit_last_threshold: std::collections::BTreeMap<String, i64>,
    /// macOS `last_effective_indicator`.
    pub last_effective_indicator: Option<String>,
    pub feed: FeedPersist,
    pub pin_tip_dismissed: bool,
    pub first_fetch_toast_shown: bool,
    /// Set when the "cookie expired" toast has been shown; cleared on a good fetch
    /// or a new cookie, so it fires once per expiry.
    pub cookie_expired_notified: bool,
    /// E6: saved accounts (cookie itself lives in Credential Manager per id).
    pub accounts: Vec<AccountRecord>,
    pub active_account_id: Option<String>,
}

/// E6: a saved claude.ai account. The cookie is stored under `id` in Credential Manager.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountRecord {
    pub id: String,
    pub label: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_macos() {
        let s = Settings::default();
        assert!(s.usage_alerts && s.status_alerts && s.shortcut_enabled);
        assert!(!s.pace_marker);
        assert_eq!(s.reset_time_style, ResetTimeStyle::Countdown);
        assert_eq!(s.appearance, Appearance::System);
        assert_eq!(s.alert_thresholds, vec![25, 50, 75, 90]);
    }

    #[test]
    fn partial_file_loads_with_defaults() {
        let s: Settings = serde_json::from_str(r#"{"paceMarker":true}"#).unwrap();
        assert!(s.pace_marker);
        assert!(s.usage_alerts);
        assert_eq!(s.shortcut, DEFAULT_SHORTCUT);
    }

    #[test]
    fn thresholds_sanitised() {
        assert_eq!(sanitize_thresholds(&[90, 0, 50, 50, 150]), vec![50, 90]);
        assert_eq!(sanitize_thresholds(&[]), vec![25, 50, 75, 90]);
    }
}
