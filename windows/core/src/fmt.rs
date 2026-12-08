//! Text the Rust side renders itself (tray tooltip). The flyout's formatting lives
//! in `windows/src/lib/format.ts`; `countdown` must match it exactly.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use chrono::{DateTime, Utc};

use crate::model::{Limit, UsageSnapshot};
use crate::state::AuthStatus;

/// Windows `NOTIFYICONDATAW.szTip` holds 128 UTF-16 units including the NUL.
const TOOLTIP_MAX_UTF16: usize = 126;

/// "5d 23h", "3h 12m" or "12m"; minutes round up so it never reads "0m" early.
///
/// Minutes = ceil(millisecond difference / 60 000). Like the Swift original,
/// parts use truncating division, so a past date gives "0m" (under a minute
/// ago) or a negative "-Nm"; callers use `time_left`, which says "now" instead.
pub fn countdown(to: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let ms = (to - now).num_milliseconds();
    let mins = (ms as f64 / 60_000.0).ceil() as i64;
    let (d, h, m) = (mins / 1440, (mins % 1440) / 60, mins % 60);
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

/// "now" when due, else "in {countdown}".
pub fn time_left(to: DateTime<Utc>, now: DateTime<Utc>) -> String {
    if to <= now {
        "now".to_string()
    } else {
        format!("in {}", countdown(to, now))
    }
}

fn limit_line(name: &str, limit: &Limit, now: DateTime<Utc>) -> String {
    match limit.resets_at {
        Some(at) => format!(
            "{name} {}% · resets {}",
            limit.utilization,
            time_left(at, now)
        ),
        None => format!("{name} {}%", limit.utilization),
    }
}

fn stale_line(last_success: Option<DateTime<Utc>>, now: DateTime<Utc>) -> String {
    let Some(at) = last_success else {
        return "Stale — not updated yet".to_string();
    };
    let mins = (now - at).num_minutes().max(0);
    if mins < 1 {
        "Stale — updated just now".to_string()
    } else if mins < 60 {
        format!("Stale — updated {mins} min ago")
    } else {
        format!("Stale — updated {}h ago", mins / 60)
    }
}

/// Tray tooltip (Windows caps tooltips at 127 chars; stay under it). Lines:
/// "ClaudeUsageBar", then per state:
/// - no cookie: "Paste your session cookie to start"
/// - expired: "Cookie expired — click to update"
/// - data: "Session 45% · resets in 2h 3m" (when there is a session),
///   "Weekly 30% · resets in 4d 2h" (the "· resets …" part is left out when
///   the limit has no reset time); "No usage data yet" before the first fetch.
/// - plus, when `stale` (OK state only): "Stale — updated {n} min ago",
///   "Stale — updated {h}h ago" from 60 minutes, "Stale — updated just now"
///   under a minute, "Stale — not updated yet" without a last success.
///
/// Lines are joined with "\n". As a safety net for absurd values the result is
/// cut to 126 UTF-16 units (the tray's buffer is 128 including the NUL).
pub fn tooltip(
    auth: AuthStatus,
    usage: Option<&UsageSnapshot>,
    stale: bool,
    last_success: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> String {
    let mut lines = vec!["ClaudeUsageBar".to_string()];
    match auth {
        AuthStatus::NoCookie => lines.push("Paste your session cookie to start".into()),
        AuthStatus::Expired => lines.push("Cookie expired — click to update".into()),
        AuthStatus::Ok => {
            match usage {
                Some(snap) => {
                    if let Some(session) = &snap.usage.session {
                        lines.push(limit_line("Session", session, now));
                    }
                    lines.push(limit_line("Weekly", &snap.usage.weekly, now));
                }
                None => lines.push("No usage data yet".into()),
            }
            if stale {
                lines.push(stale_line(last_success, now));
            }
        }
    }
    truncate_utf16(lines.join("\n"), TOOLTIP_MAX_UTF16)
}

fn truncate_utf16(s: String, max: usize) -> String {
    if s.encode_utf16().count() <= max {
        return s;
    }
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > max {
            break;
        }
        out.push(c);
    }
    out
}
