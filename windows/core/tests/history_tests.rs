use chrono::{DateTime, Duration, TimeZone, Utc};
use cub_core::history::{record, MIN_SPACING_MINUTES, RETENTION_HOURS};
use cub_core::model::{Limit, UsageData};
use cub_core::state::HistoryPoint;

fn t0() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 8, 12, 0, 0).unwrap()
}

fn usage(session: Option<i64>, weekly: i64) -> UsageData {
    UsageData {
        session: session.map(|p| Limit {
            utilization: p,
            resets_at: None,
        }),
        weekly: Limit {
            utilization: weekly,
            resets_at: None,
        },
        ..Default::default()
    }
}

#[test]
fn records_first_point() {
    let mut h = Vec::new();
    record(&mut h, &usage(Some(45), 30), t0());
    assert_eq!(
        h,
        vec![HistoryPoint {
            at: t0(),
            session: Some(45),
            weekly: 30
        }]
    );
    record(
        &mut h,
        &usage(None, 31),
        t0() + Duration::minutes(MIN_SPACING_MINUTES),
    );
    assert_eq!(h.len(), 2);
    assert_eq!(h[1].session, None);
    assert_eq!(h[1].weekly, 31);
}

#[test]
fn spacing_skips_spam() {
    let mut h = Vec::new();
    record(&mut h, &usage(Some(1), 1), t0());
    record(&mut h, &usage(Some(2), 2), t0() + Duration::seconds(30));
    record(
        &mut h,
        &usage(Some(3), 3),
        t0() + Duration::minutes(MIN_SPACING_MINUTES) - Duration::seconds(1),
    );
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].session, Some(1));
    record(&mut h, &usage(Some(4), 4), t0() + Duration::minutes(5));
    assert_eq!(h.len(), 2);
}

#[test]
fn retention_drops_old_points() {
    let start = t0();
    let mut h = vec![
        HistoryPoint {
            at: start - Duration::hours(RETENTION_HOURS) - Duration::minutes(1),
            session: Some(1),
            weekly: 1,
        },
        HistoryPoint {
            at: start - Duration::hours(RETENTION_HOURS),
            session: Some(2),
            weekly: 2,
        },
        HistoryPoint {
            at: start - Duration::minutes(1),
            session: Some(3),
            weekly: 3,
        },
    ];
    // Too soon to record, but pruning still happens.
    record(&mut h, &usage(Some(9), 9), start);
    assert_eq!(h.iter().map(|p| p.weekly).collect::<Vec<_>>(), vec![2, 3]);
    record(&mut h, &usage(Some(9), 9), start + Duration::minutes(10));
    assert_eq!(h.iter().map(|p| p.weekly).collect::<Vec<_>>(), vec![3, 9]);
}

#[test]
fn clock_moving_back_drops_future_points() {
    let mut h = Vec::new();
    record(&mut h, &usage(Some(1), 1), t0() + Duration::hours(2));
    record(&mut h, &usage(Some(2), 2), t0());
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].at, t0());
    assert_eq!(h[0].weekly, 2);
}

#[test]
fn week_of_points_stays_bounded() {
    let mut h = Vec::new();
    for i in 0..(10 * 24 * 12) {
        record(&mut h, &usage(Some(i), i), t0() + Duration::minutes(5 * i));
    }
    // 7 days at one point per 5 minutes, inclusive of the boundary point.
    assert_eq!(h.len() as i64, RETENTION_HOURS * 12 + 1);
}
