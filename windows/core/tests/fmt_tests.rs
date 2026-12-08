use chrono::{DateTime, Duration, TimeZone, Utc};
use cub_core::fmt::{countdown, time_left, tooltip};
use cub_core::model::{Limit, UsageData, UsageSnapshot};
use cub_core::state::AuthStatus;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap()
}

#[test]
fn countdown_formats() {
    let n = now();
    assert_eq!(countdown(n + Duration::minutes(12), n), "12m");
    assert_eq!(countdown(n + Duration::seconds(1), n), "1m");
    assert_eq!(countdown(n + Duration::milliseconds(1), n), "1m");
    assert_eq!(countdown(n + Duration::seconds(11 * 60 + 1), n), "12m");
    assert_eq!(countdown(n + Duration::minutes(60), n), "1h 0m");
    assert_eq!(countdown(n + Duration::minutes(3 * 60 + 12), n), "3h 12m");
    assert_eq!(countdown(n + Duration::minutes(1440), n), "1d 0h");
    assert_eq!(
        countdown(
            n + Duration::days(5) + Duration::hours(23) + Duration::minutes(59),
            n
        ),
        "5d 23h"
    );
    assert_eq!(countdown(n, n), "0m");
}

#[test]
fn time_left_formats() {
    let n = now();
    assert_eq!(time_left(n, n), "now");
    assert_eq!(time_left(n - Duration::minutes(5), n), "now");
    assert_eq!(time_left(n + Duration::minutes(123), n), "in 2h 3m");
}

fn snap(session: Option<(i64, Option<i64>)>, weekly: (i64, Option<i64>)) -> UsageSnapshot {
    let n = now();
    let lim = |(p, mins): (i64, Option<i64>)| Limit {
        utilization: p,
        resets_at: mins.map(|m| n + Duration::minutes(m)),
    };
    UsageSnapshot {
        usage: UsageData {
            session: session.map(lim),
            weekly: lim(weekly),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

#[test]
fn tooltip_no_cookie_and_expired() {
    let n = now();
    assert_eq!(
        tooltip(AuthStatus::NoCookie, None, false, None, n),
        "ClaudeUsageBar\nPaste your session cookie to start"
    );
    let s = snap(Some((45, Some(60))), (30, Some(60)));
    assert_eq!(
        tooltip(AuthStatus::Expired, Some(&s), true, Some(n), n),
        "ClaudeUsageBar\nCookie expired — click to update"
    );
}

#[test]
fn tooltip_with_data() {
    let n = now();
    let s = snap(Some((45, Some(123))), (30, Some(4 * 1440 + 120)));
    assert_eq!(
        tooltip(AuthStatus::Ok, Some(&s), false, Some(n), n),
        "ClaudeUsageBar\nSession 45% · resets in 2h 3m\nWeekly 30% · resets in 4d 2h"
    );
    // No session limit → weekly only; missing reset → no "resets" part.
    let s = snap(None, (30, None));
    assert_eq!(
        tooltip(AuthStatus::Ok, Some(&s), false, Some(n), n),
        "ClaudeUsageBar\nWeekly 30%"
    );
    // Due reset reads "now".
    let s = snap(Some((100, Some(-5))), (30, Some(10)));
    assert_eq!(
        tooltip(AuthStatus::Ok, Some(&s), false, Some(n), n),
        "ClaudeUsageBar\nSession 100% · resets now\nWeekly 30% · resets in 10m"
    );
    assert_eq!(
        tooltip(AuthStatus::Ok, None, false, None, n),
        "ClaudeUsageBar\nNo usage data yet"
    );
}

#[test]
fn tooltip_stale_lines() {
    let n = now();
    let s = snap(None, (30, None));
    let tip = |last: Option<DateTime<Utc>>| tooltip(AuthStatus::Ok, Some(&s), true, last, n);
    assert!(tip(Some(n - Duration::minutes(7))).ends_with("\nStale — updated 7 min ago"));
    assert!(tip(Some(n - Duration::minutes(59))).ends_with("\nStale — updated 59 min ago"));
    assert!(tip(Some(n - Duration::minutes(60))).ends_with("\nStale — updated 1h ago"));
    assert!(tip(Some(n - Duration::minutes(185))).ends_with("\nStale — updated 3h ago"));
    assert!(tip(Some(n - Duration::seconds(20))).ends_with("\nStale — updated just now"));
    assert!(tip(None).ends_with("\nStale — not updated yet"));
    // Not stale → no stale line.
    assert!(!tooltip(
        AuthStatus::Ok,
        Some(&s),
        false,
        Some(n - Duration::hours(3)),
        n
    )
    .contains("Stale"));
}

#[test]
fn tooltip_always_under_127() {
    let n = now();
    let long = Some(n - Duration::days(400));
    let cases = [
        snap(
            Some((140, Some(6 * 1440 + 23 * 60 + 59))),
            (140, Some(6 * 1440 + 1439)),
        ),
        snap(Some((999, Some(99 * 1440))), (9999, Some(999 * 1440))),
        snap(
            Some((i64::MAX, Some(1_000_000_000))),
            (i64::MIN, Some(1_000_000_000)),
        ),
        snap(None, (140, Some(5))),
    ];
    for auth in [AuthStatus::NoCookie, AuthStatus::Ok, AuthStatus::Expired] {
        for stale in [false, true] {
            for last in [None, Some(n), long] {
                assert!(utf16_len(&tooltip(auth, None, stale, last, n)) < 127);
                for s in &cases {
                    let t = tooltip(auth, Some(s), stale, last, n);
                    assert!(utf16_len(&t) < 127, "{} chars: {t}", utf16_len(&t));
                }
            }
        }
    }
    // A realistic worst case is not truncated at all.
    let t = tooltip(AuthStatus::Ok, Some(&cases[0]), true, long, n);
    assert!(t.ends_with("Stale — updated 9600h ago"), "{t}");
}
