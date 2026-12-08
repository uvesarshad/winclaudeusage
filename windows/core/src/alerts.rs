//! Usage-threshold alert rules (pure).
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//! Behaviour source of truth: `checkNotificationThresholds` in app/ClaudeUsageBar.swift.

use crate::model::HeadlineKind;
use crate::status::Toast;

/// Exact port of macOS `checkNotificationThresholds`.
///
/// When `enabled` is false: returns nothing and does NOT touch `last` (the macOS
/// guard returns before the re-arm step). Otherwise, for each threshold in
/// ascending order with `percent >= t && *last < t`, records it (and sets `*last = t`).
/// Then, if `percent < *last`, re-arms `*last` to the highest threshold `<= percent`
/// (or 0). Returns the thresholds crossed, in order.
///
/// Several thresholds can cross in one call (0 → 80 returns `[25, 50, 75]`); macOS
/// sends one notification per crossing, each showing the current percent. The list is
/// sorted (and deduplicated) here, so a custom list may be passed in any order.
pub fn check_thresholds(
    percent: i64,
    enabled: bool,
    last: &mut i64,
    thresholds: &[i64],
) -> Vec<i64> {
    if !enabled {
        return Vec::new();
    }
    let mut sorted = thresholds.to_vec();
    sorted.sort_unstable();
    sorted.dedup();

    let mut crossed = Vec::new();
    for &t in &sorted {
        if percent >= t && *last < t {
            crossed.push(t);
            *last = t;
        }
    }
    if percent < *last {
        *last = sorted
            .iter()
            .copied()
            .filter(|&t| t <= percent)
            .max()
            .unwrap_or(0);
    }
    crossed
}

const USAGE_TITLE: &str = "Claude Usage Alert";

/// "Claude Usage Alert" / "You've reached {percent}% of your 5-hour session limit"
/// (or "weekly limit" when the headline is weekly).
pub fn usage_toast(percent: i64, kind: HeadlineKind) -> Toast {
    let label = match kind {
        HeadlineKind::Session => "5-hour session",
        HeadlineKind::Weekly => "weekly",
    };
    Toast {
        title: USAGE_TITLE.into(),
        body: format!("You've reached {percent}% of your {label} limit"),
    }
}

/// E3 per-limit alert text. `limit_name` e.g. "weekly Sonnet", "weekly Fable", "extra usage".
/// Body: "You've reached {percent}% of your {limit_name} limit".
pub fn per_limit_toast(percent: i64, limit_name: &str) -> Toast {
    Toast {
        title: USAGE_TITLE.into(),
        body: format!("You've reached {percent}% of your {limit_name} limit"),
    }
}

/// "Claude Usage Alert" / "Test notification - You've reached 75% of your 5-hour session limit"
pub fn test_toast() -> Toast {
    Toast {
        title: USAGE_TITLE.into(),
        body: "Test notification - You've reached 75% of your 5-hour session limit".into(),
    }
}

/// The single cookie-expired toast: "Claude cookie expired" /
/// "Usage can't update until you paste a new session cookie. Click to open ClaudeUsageBar."
pub fn cookie_expired_toast() -> Toast {
    Toast {
        title: "Claude cookie expired".into(),
        body:
            "Usage can't update until you paste a new session cookie. Click to open ClaudeUsageBar."
                .into(),
    }
}

/// R6: toast on the first successful fetch, telling the user where the icon is.
/// "ClaudeUsageBar is running" / "Session at {p}% — the icon is in the system tray. Pin it
/// to the taskbar to keep it visible." (starts "Weekly usage at {p}% — …" when the
/// headline is weekly). The dash is an em dash (U+2014).
pub fn first_fetch_toast(percent: i64, kind: HeadlineKind) -> Toast {
    let lead = match kind {
        HeadlineKind::Session => "Session",
        HeadlineKind::Weekly => "Weekly usage",
    };
    Toast {
        title: "ClaudeUsageBar is running".into(),
        body: format!(
            "{lead} at {percent}% \u{2014} the icon is in the system tray. \
             Pin it to the taskbar to keep it visible."
        ),
    }
}
