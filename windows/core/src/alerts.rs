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
pub fn check_thresholds(
    _percent: i64,
    _enabled: bool,
    _last: &mut i64,
    _thresholds: &[i64],
) -> Vec<i64> {
    todo!("wave 1: alerts")
}

/// "Claude Usage Alert" / "You've reached {percent}% of your 5-hour session limit"
/// (or "weekly limit" when the headline is weekly).
pub fn usage_toast(_percent: i64, _kind: HeadlineKind) -> Toast {
    todo!("wave 1: alerts")
}

/// E3 per-limit alert text. `limit_name` e.g. "weekly Sonnet", "weekly Fable", "extra usage".
pub fn per_limit_toast(_percent: i64, _limit_name: &str) -> Toast {
    todo!("wave 1: alerts")
}

/// "Claude Usage Alert" / "Test notification - You've reached 75% of your 5-hour session limit"
pub fn test_toast() -> Toast {
    todo!("wave 1: alerts")
}

/// The single cookie-expired toast.
pub fn cookie_expired_toast() -> Toast {
    todo!("wave 1: alerts")
}

/// R6: toast on the first successful fetch, telling the user where the icon is.
pub fn first_fetch_toast(_percent: i64, _kind: HeadlineKind) -> Toast {
    todo!("wave 1: alerts")
}
