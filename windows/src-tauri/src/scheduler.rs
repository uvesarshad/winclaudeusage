//! Polling (plan §4): fetch on launch, usage + status every 5 min, feed every 3 h,
//! refresh on wake from sleep and on network reconnect, back-off after repeated
//! failures. At most one usage fetch in flight (enforced by the engine).
//!
//! One background task ticks every [`TICK`]. Each tick advances the "time since"
//! counters by the larger of the monotonic and the wall-clock step, so time spent
//! asleep counts whether or not the monotonic clock ran during sleep. A wall-clock
//! step more than [`WAKE_SLACK`] beyond the tick means the machine slept: usage and
//! status refresh at once. While fetches are failing (and the cookie is not
//! expired) each tick probes connectivity; an offline→online transition refreshes
//! immediately instead of waiting out the back-off. The tray tooltip is redrawn
//! every minute (countdown), and a change in the OS theme / high contrast restyles
//! the flyout within one tick.
//!
//! The timing decisions are small pure helpers (`step`, `is_wake_jump`,
//! `usage_due`, `backoff_delay`) covered by unit tests.
//!
//! FROZEN CONTRACT (wave 0): `start`, `backoff_delay`.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant, SystemTime};

use log::info;
use tauri::AppHandle;

use crate::engine::Engine;
use crate::system::{self, SystemLook};

pub const USAGE_INTERVAL: Duration = Duration::from_secs(5 * 60);
pub const FEED_INTERVAL: Duration = Duration::from_secs(3 * 3600);

/// Scheduler resolution.
const TICK: Duration = Duration::from_secs(30);
/// Tray tooltip countdown refresh.
const TRAY_INTERVAL: Duration = Duration::from_secs(60);
/// A wall-clock step this much longer than the tick means the machine slept.
const WAKE_SLACK: Duration = Duration::from_secs(2 * 60);
/// Back-off ceiling.
const MAX_BACKOFF: Duration = Duration::from_secs(30 * 60);
/// Connectivity probe target (the status page host; same CDN as claude.ai).
const PROBE_HOST: &str = "status.claude.com:443";
const PROBE_CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Upper bound on a whole probe, DNS included (DNS has no timeout of its own).
const PROBE_TOTAL_TIMEOUT: Duration = Duration::from_secs(6);

/// Spawn the background loops.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move { run(app).await });
}

/// Delay before the next usage fetch after `failures` consecutive failures:
/// 5 min normally; after 3+ failures double each time, capped at 30 min.
pub fn backoff_delay(failures: u32) -> Duration {
    if failures < 3 {
        return USAGE_INTERVAL;
    }
    // 3 → 10 min, 4 → 20 min, 5+ → 30 min (cap). Shift bounded to avoid overflow.
    let doublings = (failures - 2).min(4);
    (USAGE_INTERVAL * (1u32 << doublings)).min(MAX_BACKOFF)
}

/// Time to credit to the counters for one tick: the larger of the monotonic and
/// wall-clock steps. `wall` is `None` when the wall clock went backwards.
fn step(mono: Duration, wall: Option<Duration>) -> Duration {
    wall.map_or(mono, |w| w.max(mono))
}

/// The wall clock advanced more than [`WAKE_SLACK`] beyond the expected tick:
/// the machine was asleep (or the clock jumped forward, which is harmless).
fn is_wake_jump(wall: Option<Duration>, expected: Duration) -> bool {
    wall.is_some_and(|w| w > expected + WAKE_SLACK)
}

/// Usage + status are due once the back-off delay for the current failure count
/// has elapsed since the last run.
fn usage_due(since_last: Duration, failures: u32) -> bool {
    since_last >= backoff_delay(failures)
}

/// An offline→online transition (first observation counts as no transition).
fn is_reconnect(previous: Option<bool>, online_now: bool) -> bool {
    previous == Some(false) && online_now
}

/// Blocking TCP connect to [`PROBE_HOST`]; any resolved address answering = online.
fn probe_blocking() -> bool {
    let Ok(addrs) = PROBE_HOST.to_socket_addrs() else {
        return false;
    };
    addrs
        .into_iter()
        .any(|a| TcpStream::connect_timeout(&a, PROBE_CONNECT_TIMEOUT).is_ok())
}

async fn probe_online() -> bool {
    let handle = tauri::async_runtime::spawn_blocking(probe_blocking);
    matches!(
        tokio::time::timeout(PROBE_TOTAL_TIMEOUT, handle).await,
        Ok(Ok(true))
    )
}

async fn run(app: AppHandle) {
    let engine = Engine::get(&app);

    // Launch fetch: usage + status + feed (feed also runs the update check).
    engine.refresh_all();

    let mut since_usage = Duration::ZERO;
    let mut since_feed = Duration::ZERO;
    let mut since_tray = Duration::ZERO;
    let mut prev_mono = Instant::now();
    let mut prev_wall = SystemTime::now();
    let mut prev_online: Option<bool> = None;
    // Setup already applied the current look; only react to changes from here.
    let mut prev_look: SystemLook = system::detect();

    loop {
        tokio::time::sleep(TICK).await;

        let (now_mono, now_wall) = (Instant::now(), SystemTime::now());
        let mono = now_mono.duration_since(prev_mono);
        let wall = now_wall.duration_since(prev_wall).ok();
        prev_mono = now_mono;
        prev_wall = now_wall;

        let dt = step(mono, wall);
        since_usage += dt;
        since_feed += dt;
        since_tray += dt;

        // Usage + status: wake, reconnect, or the (backed-off) interval.
        let mut refresh_now = false;
        if is_wake_jump(wall, TICK) {
            info!(
                "wake from sleep detected ({}s wall-clock gap); refreshing",
                wall.map_or(0, |w| w.as_secs())
            );
            refresh_now = true;
        }

        if engine.is_stale_or_failing() {
            let online = probe_online().await;
            if is_reconnect(prev_online, online) {
                info!("network reconnected; refreshing");
                refresh_now = true;
            }
            prev_online = Some(online);
        } else {
            prev_online = None;
        }

        if refresh_now || usage_due(since_usage, engine.consecutive_failures()) {
            since_usage = Duration::ZERO;
            engine.refresh_usage_and_status();
        }

        if since_feed >= FEED_INTERVAL {
            since_feed = Duration::ZERO;
            let e = engine.clone();
            tauri::async_runtime::spawn(async move { e.refresh_feed().await });
        }

        if since_tray >= TRAY_INTERVAL {
            since_tray = Duration::ZERO;
            engine.update_tray(false);
        }

        // Live theme / high-contrast follow.
        let look = system::detect();
        if look != prev_look {
            prev_look = look;
            engine.refresh_system();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);

    #[test]
    fn backoff_is_five_minutes_below_three_failures() {
        for f in 0..3 {
            assert_eq!(backoff_delay(f), 5 * MIN, "failures={f}");
        }
    }

    #[test]
    fn backoff_doubles_then_caps_at_thirty_minutes() {
        assert_eq!(backoff_delay(3), 10 * MIN);
        assert_eq!(backoff_delay(4), 20 * MIN);
        assert_eq!(backoff_delay(5), 30 * MIN);
        assert_eq!(backoff_delay(6), 30 * MIN);
        assert_eq!(backoff_delay(100), 30 * MIN);
        assert_eq!(backoff_delay(u32::MAX), 30 * MIN);
    }

    #[test]
    fn step_takes_the_larger_clock() {
        let s = Duration::from_secs;
        assert_eq!(step(s(30), Some(s(30))), s(30));
        // Monotonic clock paused during sleep: the wall clock wins.
        assert_eq!(step(s(30), Some(s(3600))), s(3600));
        // Wall clock set back: fall back to the monotonic step.
        assert_eq!(step(s(30), None), s(30));
        assert_eq!(step(s(31), Some(s(29))), s(31));
    }

    #[test]
    fn wake_jump_needs_more_than_two_minutes_beyond_the_tick() {
        let s = Duration::from_secs;
        assert!(!is_wake_jump(Some(s(30)), TICK));
        assert!(!is_wake_jump(Some(s(150)), TICK)); // exactly tick + 2 min
        assert!(is_wake_jump(Some(s(151)), TICK));
        assert!(is_wake_jump(Some(s(8 * 3600)), TICK));
        assert!(!is_wake_jump(None, TICK));
    }

    #[test]
    fn usage_due_follows_backoff() {
        assert!(!usage_due(4 * MIN, 0));
        assert!(usage_due(5 * MIN, 0));
        assert!(!usage_due(9 * MIN, 3));
        assert!(usage_due(10 * MIN, 3));
        assert!(!usage_due(29 * MIN, 9));
        assert!(usage_due(30 * MIN, 9));
    }

    #[test]
    fn reconnect_only_on_offline_to_online() {
        assert!(is_reconnect(Some(false), true));
        assert!(!is_reconnect(None, true));
        assert!(!is_reconnect(Some(true), true));
        assert!(!is_reconnect(Some(false), false));
        assert!(!is_reconnect(Some(true), false));
    }
}
