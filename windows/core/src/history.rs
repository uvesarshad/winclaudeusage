//! E2: local usage history for the sparkline (pure rules; file IO in the app crate).
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use chrono::{DateTime, Duration, Utc};

use crate::model::UsageData;
use crate::state::HistoryPoint;

/// Keep this much history.
pub const RETENTION_HOURS: i64 = 7 * 24;
/// Don't record more often than this (manual refresh spam).
pub const MIN_SPACING_MINUTES: i64 = 4;

/// Append a point for `usage` at `now` unless the last point is newer than
/// `MIN_SPACING_MINUTES`, then drop points older than `RETENTION_HOURS`.
///
/// - A point exactly `MIN_SPACING_MINUTES` after the last one is recorded.
/// - The point stores the session percent (`None` when the plan has no
///   session limit) and the weekly percent.
/// - Points dated after `now` (the clock moved back) are dropped first, so a
///   clock change can't stall recording or leave the history out of order.
/// - A point exactly `RETENTION_HOURS` old is kept.
/// - `history` is assumed to be in time order (it only ever grows by appending).
pub fn record(history: &mut Vec<HistoryPoint>, usage: &UsageData, now: DateTime<Utc>) {
    history.retain(|p| p.at <= now);
    let due = history
        .last()
        .is_none_or(|last| now - last.at >= Duration::minutes(MIN_SPACING_MINUTES));
    if due {
        history.push(HistoryPoint {
            at: now,
            session: usage.session.as_ref().map(|s| s.utilization),
            weekly: usage.weekly.utilization,
        });
    }
    let cutoff = now - Duration::hours(RETENTION_HOURS);
    history.retain(|p| p.at >= cutoff);
}
