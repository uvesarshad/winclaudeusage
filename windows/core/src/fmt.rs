//! Text the Rust side renders itself (tray tooltip). The flyout's formatting lives
//! in `windows/src/lib/format.ts`; `countdown` must match it exactly.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use chrono::{DateTime, Utc};

use crate::model::UsageSnapshot;
use crate::state::AuthStatus;

/// "5d 23h", "3h 12m" or "12m"; minutes round up so it never reads "0m" early.
pub fn countdown(_to: DateTime<Utc>, _now: DateTime<Utc>) -> String {
    todo!("wave 1: tray")
}

/// "now" when due, else "in {countdown}".
pub fn time_left(_to: DateTime<Utc>, _now: DateTime<Utc>) -> String {
    todo!("wave 1: tray")
}

/// Tray tooltip (Windows caps tooltips at 127 chars; stay under it). Lines:
/// "ClaudeUsageBar", then per state:
/// - no cookie: "Paste your session cookie to start"
/// - expired: "Cookie expired — click to update"
/// - data: "Session 45% · resets in 2h 3m" (when there is a session),
///   "Weekly 30% · resets in 4d 2h", plus "Stale — last updated {n} min ago" when stale.
pub fn tooltip(
    _auth: AuthStatus,
    _usage: Option<&UsageSnapshot>,
    _stale: bool,
    _last_success: Option<DateTime<Utc>>,
    _now: DateTime<Utc>,
) -> String {
    todo!("wave 1: tray")
}
