//! Polling (plan §4): fetch on launch, usage + status every 5 min, feed every 3 h,
//! refresh on wake from sleep and on network reconnect, back-off after repeated
//! failures. At most one usage fetch in flight (enforced by the engine).
//!
//! FROZEN CONTRACT (wave 0): `start`, `backoff_delay`.

use std::time::Duration;

use tauri::AppHandle;

pub const USAGE_INTERVAL: Duration = Duration::from_secs(5 * 60);
pub const FEED_INTERVAL: Duration = Duration::from_secs(3 * 3600);

/// Spawn the background loops.
pub fn start(_app: &AppHandle) {
    todo!("wave 2: scheduler")
}

/// Delay before the next usage fetch after `failures` consecutive failures:
/// 5 min normally; after 3+ failures double each time, capped at 30 min.
pub fn backoff_delay(_failures: u32) -> Duration {
    todo!("wave 2: scheduler")
}
