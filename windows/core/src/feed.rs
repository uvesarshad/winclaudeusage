//! Update/announcement feed (`latest.json`): banner + message-card logic.
//!
//! FROZEN CONTRACT (wave 0): types and signatures below.
//! Behaviour source of truth: `UpdateManager` in app/ClaudeUsageBar.swift.
//! The Windows app reads its own feed (settings `feed_url`), never the macOS one.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::FeedPersist;
use crate::status::Toast;

/// Hosts banner/feed URLs may point at (exact host or any subdomain), https only.
/// The fork's repo lives on github.com; githubusercontent serves the raw feed.
pub const ALLOWED_HOST_SUFFIXES: &[&str] =
    &["github.com", "githubusercontent.com", "claudeusagebar.com"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BannerButton {
    pub label: String,
    /// Validated against the allowlist; `None` when absent.
    pub url: Option<String>,
    /// "dismiss" closes the banner; "install" runs the auto-updater (Windows addition).
    pub action: Option<String>,
    /// "primary" | "secondary" | None
    pub style: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    pub version: String,
    pub title: String,
    pub body: String,
    pub buttons: Vec<BannerButton>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub id: String,
    pub heading: Option<String>,
    pub title: String,
    pub body: String,
    pub buttons: Vec<BannerButton>,
    pub notify: bool,
    pub notif_title: String,
    pub notif_body: String,
}

/// Parsed feed payload.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub update: Option<AvailableUpdate>,
    pub message: Option<Announcement>,
}

/// What the flyout shows in the banner slot (already picked).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum BannerView {
    Update {
        version: String,
        title: String,
        body: String,
        buttons: Vec<BannerButton>,
    },
    Message {
        id: String,
        heading: Option<String>,
        title: String,
        body: String,
        buttons: Vec<BannerButton>,
    },
}

/// Live feed state after applying a fetch (macOS `available` + `announcement`).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedState {
    pub available: Option<AvailableUpdate>,
    pub announcement: Option<Announcement>,
}

/// https + allowlisted host (exact or subdomain), case-insensitive.
pub fn is_safe_url(_url: &str) -> bool {
    todo!("wave 1: feed")
}

/// Dotted numeric compare; missing parts are 0, non-numeric parts are 0.
pub fn is_newer(_remote: &str, _current: &str) -> bool {
    todo!("wave 1: feed")
}

/// Parse `buttons` (dropping empty labels and unsafe URLs), else legacy
/// `download_url` → [Download (primary), Later (dismiss)], else [].
pub fn parse_buttons(_json: &Value) -> Vec<BannerButton> {
    todo!("wave 1: feed")
}

/// Parse latest.json: legacy version channel + `message` channel.
pub fn parse_feed(_json: &Value) -> Feed {
    todo!("wave 1: feed")
}

/// Apply a freshly fetched feed exactly like macOS `UpdateManager.fetch`:
/// records first-seen times, sets `state`, and returns the toasts to show
/// (update once per version; message once per id, seeded silently on first run).
/// `now` is seconds since the Unix epoch.
pub fn apply_feed(
    _feed: &Feed,
    _current_version: &str,
    _persist: &mut FeedPersist,
    _state: &mut FeedState,
    _now: f64,
) -> Vec<Toast> {
    todo!("wave 1: feed")
}

/// The banner on screen: newest first-seen wins, ties go to the update; a
/// dismissed update version does not show.
pub fn visible_banner(_state: &FeedState, _persist: &FeedPersist) -> Option<BannerView> {
    todo!("wave 1: feed")
}

/// Dismiss the banner on screen; the other one, if any, shows next.
pub fn dismiss_current(_state: &mut FeedState, _persist: &mut FeedPersist) {
    todo!("wave 1: feed")
}
