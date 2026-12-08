//! E2: local usage history for the sparkline (pure rules; file IO in the app crate).
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use chrono::{DateTime, Utc};

use crate::model::UsageData;
use crate::state::HistoryPoint;

/// Keep this much history.
pub const RETENTION_HOURS: i64 = 7 * 24;
/// Don't record more often than this (manual refresh spam).
pub const MIN_SPACING_MINUTES: i64 = 4;

/// Append a point for `usage` at `now` unless the last point is newer than
/// `MIN_SPACING_MINUTES`, then drop points older than `RETENTION_HOURS`.
pub fn record(_history: &mut Vec<HistoryPoint>, _usage: &UsageData, _now: DateTime<Utc>) {
    todo!("wave 3: history")
}
