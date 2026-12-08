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
///
/// Hand-rolled (no `url` crate). The authority is everything after `https://`
/// up to the first `/`, `\`, `?` or `#` (browsers treat `\` like `/`, so
/// `https://evil.com\@github.com` is evil.com). Userinfo is stripped up to the
/// *last* `@`, then `:port` (digits only). Stricter than macOS on purpose:
/// URLs containing whitespace/control characters, bracketed (IPv6) hosts,
/// percent-encoded hosts and hosts with characters outside `[a-z0-9.-]` are
/// rejected, as is a trailing-dot host (`github.com.`). The scheme is matched
/// case-insensitively (`HTTPS://` is https).
pub fn is_safe_url(url: &str) -> bool {
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some(scheme_end) = url.find("://") else {
        return false;
    };
    if !url[..scheme_end].eq_ignore_ascii_case("https") {
        return false;
    }
    let rest = &url[scheme_end + 3..];
    let authority_end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let host_port = match authority.rfind('@') {
        Some(i) => &authority[i + 1..],
        None => authority,
    };
    let host = match host_port.find(':') {
        Some(i) => {
            if !host_port[i + 1..].chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
            &host_port[..i]
        }
        None => host_port,
    };
    let host = host.to_ascii_lowercase();
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
    {
        return false;
    }
    ALLOWED_HOST_SUFFIXES.iter().any(|suffix| {
        host == *suffix
            || host
                .strip_suffix(suffix)
                .is_some_and(|prefix| prefix.len() > 1 && prefix.ends_with('.'))
    })
}

/// Dotted numeric compare; missing parts are 0, non-numeric parts are 0.
///
/// Mirrors Swift `split(separator: ".")` + `Int(part) ?? 0`: empty parts are
/// skipped ("1..2" is "1.2") and "1.2.3-beta" compares its last part as 0.
pub fn is_newer(remote: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<i64> {
        v.split('.')
            .filter(|p| !p.is_empty())
            .map(|p| p.parse::<i64>().unwrap_or(0))
            .collect()
    };
    let (r, c) = (parts(remote), parts(current));
    for i in 0..r.len().max(c.len()) {
        let a = r.get(i).copied().unwrap_or(0);
        let b = c.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

fn str_field(json: &Value, key: &str) -> Option<String> {
    json.get(key).and_then(Value::as_str).map(str::to_string)
}

/// Parse `buttons` (dropping empty labels and unsafe URLs), else legacy
/// `download_url` → [Download (primary), Later (dismiss)], else [].
///
/// Like the Swift `as? [[String: Any]]` cast, `buttons` is only used when it is
/// an array whose every element is an object; otherwise the legacy field is
/// tried. A `buttons` array whose entries are all dropped yields [] (no
/// fallback). A non-string or empty-string `url` counts as absent (Swift's
/// `URL(string: "")` is nil), so that button is kept without a link.
/// `action` is passed through untouched ("dismiss", or the Windows "install").
pub fn parse_buttons(json: &Value) -> Vec<BannerButton> {
    if let Some(raw) = json.get("buttons").and_then(Value::as_array) {
        if raw.iter().all(Value::is_object) {
            return raw
                .iter()
                .filter_map(|b| {
                    let label = str_field(b, "label").filter(|l| !l.is_empty())?;
                    let url = str_field(b, "url").filter(|u| !u.is_empty());
                    if url.as_deref().is_some_and(|u| !is_safe_url(u)) {
                        return None;
                    }
                    Some(BannerButton {
                        label,
                        url,
                        action: str_field(b, "action"),
                        style: str_field(b, "style"),
                    })
                })
                .collect();
        }
    }
    if let Some(url) = str_field(json, "download_url").filter(|u| is_safe_url(u)) {
        return vec![
            BannerButton {
                label: "Download".into(),
                url: Some(url),
                action: None,
                style: Some("primary".into()),
            },
            BannerButton {
                label: "Later".into(),
                url: None,
                action: Some("dismiss".into()),
                style: None,
            },
        ];
    }
    Vec::new()
}

/// Parse latest.json: legacy version channel + `message` channel.
///
/// Update channel: needs `version`, `title` and `description` strings.
/// Message channel: needs a `message` object with a non-empty string `id`;
/// `title`/`body` default to "", `notify` to true, `notification.title` to the
/// title (or "ClaudeUsageBar" when the title is empty), `notification.body` to
/// the body.
pub fn parse_feed(json: &Value) -> Feed {
    let update = match (
        str_field(json, "version"),
        str_field(json, "title"),
        str_field(json, "description"),
    ) {
        (Some(version), Some(title), Some(body)) => Some(AvailableUpdate {
            version,
            title,
            body,
            buttons: parse_buttons(json),
        }),
        _ => None,
    };

    let message = json
        .get("message")
        .filter(|m| m.is_object())
        .and_then(|msg| {
            let id = str_field(msg, "id").filter(|id| !id.is_empty())?;
            let title = str_field(msg, "title").unwrap_or_default();
            let body = str_field(msg, "body").unwrap_or_default();
            let notif = msg.get("notification").filter(|n| n.is_object());
            let notif_title = notif
                .and_then(|n| str_field(n, "title"))
                .unwrap_or_else(|| {
                    if title.is_empty() {
                        "ClaudeUsageBar".to_string()
                    } else {
                        title.clone()
                    }
                });
            let notif_body = notif
                .and_then(|n| str_field(n, "body"))
                .unwrap_or_else(|| body.clone());
            Some(Announcement {
                id,
                heading: str_field(msg, "heading"),
                title,
                body,
                buttons: parse_buttons(msg),
                notify: msg.get("notify").and_then(Value::as_bool).unwrap_or(true),
                notif_title,
                notif_body,
            })
        });

    Feed { update, message }
}

/// Apply a freshly fetched feed exactly like macOS `UpdateManager.fetch`:
/// records first-seen times, sets `state`, and returns the toasts to show
/// (update once per version; message once per id, seeded silently on first run).
/// `now` is seconds since the Unix epoch.
///
/// Details carried over from macOS:
/// - `update_seen_*` is recorded only for a version newer than `current_version`
///   that differs from the one already recorded; `message_seen_*` for any new id.
/// - `state.available` is set only for a newer version (a dismissed version is
///   still "available"; `visible_banner` hides it). No newer update → `None`.
/// - `state.announcement` is `None` when its id was dismissed; the toast logic
///   still runs for it.
/// - The first message ever seen (`last_shown_message_id` is `None`) is recorded
///   without a toast, so upgrading users are not pinged for a message that is
///   already live. A new message with `notify: false` is marked shown silently.
pub fn apply_feed(
    feed: &Feed,
    current_version: &str,
    persist: &mut FeedPersist,
    state: &mut FeedState,
    now: f64,
) -> Vec<Toast> {
    let mut toasts = Vec::new();
    let newer = feed
        .update
        .as_ref()
        .filter(|u| is_newer(&u.version, current_version));

    if let Some(update) = newer {
        if persist.update_seen_version.as_deref() != Some(update.version.as_str()) {
            persist.update_seen_version = Some(update.version.clone());
            persist.update_seen_at = now;
        }
    }
    if let Some(ann) = &feed.message {
        if persist.message_seen_id.as_deref() != Some(ann.id.as_str()) {
            persist.message_seen_id = Some(ann.id.clone());
            persist.message_seen_at = now;
        }
    }

    match newer {
        Some(update) => {
            state.available = Some(update.clone());
            if persist.last_notified_update_version.as_deref() != Some(update.version.as_str()) {
                toasts.push(Toast {
                    title: format!("ClaudeUsageBar {} is available", update.version),
                    body: update.title.clone(),
                });
                persist.last_notified_update_version = Some(update.version.clone());
            }
        }
        None => state.available = None,
    }

    match &feed.message {
        Some(ann) => {
            let dismissed = persist.dismissed_message_id.as_deref() == Some(ann.id.as_str());
            state.announcement = if dismissed { None } else { Some(ann.clone()) };
            match persist.last_shown_message_id.as_deref() {
                None => persist.last_shown_message_id = Some(ann.id.clone()),
                Some(last) if last != ann.id => {
                    if ann.notify {
                        toasts.push(Toast {
                            title: ann.notif_title.clone(),
                            body: ann.notif_body.clone(),
                        });
                    }
                    persist.last_shown_message_id = Some(ann.id.clone());
                }
                Some(_) => {}
            }
        }
        None => state.announcement = None,
    }

    toasts
}

/// Which banner is on screen (macOS `pickBanner`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    None,
    Message,
    Update,
}

fn pick(state: &FeedState, persist: &FeedPersist) -> Pick {
    let has_message = state.announcement.is_some();
    let has_update = state
        .available
        .as_ref()
        .is_some_and(|u| persist.dismissed_update_version.as_deref() != Some(u.version.as_str()));
    match (has_message, has_update) {
        (false, false) => Pick::None,
        (true, false) => Pick::Message,
        (false, true) => Pick::Update,
        (true, true) => {
            if persist.update_seen_at >= persist.message_seen_at {
                Pick::Update
            } else {
                Pick::Message
            }
        }
    }
}

/// The banner on screen: newest first-seen wins, ties go to the update; a
/// dismissed update version does not show.
pub fn visible_banner(state: &FeedState, persist: &FeedPersist) -> Option<BannerView> {
    match pick(state, persist) {
        Pick::None => None,
        Pick::Message => state.announcement.as_ref().map(|a| BannerView::Message {
            id: a.id.clone(),
            heading: a.heading.clone(),
            title: a.title.clone(),
            body: a.body.clone(),
            buttons: a.buttons.clone(),
        }),
        Pick::Update => state.available.as_ref().map(|u| BannerView::Update {
            version: u.version.clone(),
            title: u.title.clone(),
            body: u.body.clone(),
            buttons: u.buttons.clone(),
        }),
    }
}

/// Dismiss the banner on screen; the other one, if any, shows next.
///
/// Exactly macOS `dismissCurrent`: if the message is on screen, remember its id
/// and clear it. Otherwise remember the available update's version (if any) and
/// clear `available`, even when nothing was visible.
pub fn dismiss_current(state: &mut FeedState, persist: &mut FeedPersist) {
    if pick(state, persist) == Pick::Message {
        if let Some(a) = state.announcement.take() {
            persist.dismissed_message_id = Some(a.id);
            return;
        }
    }
    if let Some(u) = &state.available {
        persist.dismissed_update_version = Some(u.version.clone());
    }
    state.available = None;
}
