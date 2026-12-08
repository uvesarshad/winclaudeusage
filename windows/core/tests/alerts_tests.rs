//! Usage-threshold alert rules and toast texts.

use cub_core::alerts::*;
use cub_core::model::HeadlineKind;

const T: [i64; 4] = [25, 50, 75, 90];

#[test]
fn single_crossing() {
    let mut last = 0;
    assert_eq!(check_thresholds(30, true, &mut last, &T), vec![25]);
    assert_eq!(last, 25);
    // Same band: nothing new.
    assert!(check_thresholds(40, true, &mut last, &T).is_empty());
    assert_eq!(last, 25);
}

#[test]
fn multiple_crossings_in_one_call() {
    let mut last = 0;
    assert_eq!(check_thresholds(80, true, &mut last, &T), vec![25, 50, 75]);
    assert_eq!(last, 75);
    assert_eq!(check_thresholds(100, true, &mut last, &T), vec![90]);
    assert_eq!(last, 90);
    assert!(check_thresholds(100, true, &mut last, &T).is_empty());
}

#[test]
fn exact_threshold_counts() {
    let mut last = 0;
    assert_eq!(check_thresholds(25, true, &mut last, &T), vec![25]);
    assert!(check_thresholds(24, true, &mut last, &T).is_empty());
    assert_eq!(last, 0);
}

#[test]
fn rearm_on_drop() {
    let mut last = 90;
    // Drop to 60: re-arm to 50, nothing fires.
    assert!(check_thresholds(60, true, &mut last, &T).is_empty());
    assert_eq!(last, 50);
    // Rise to 76: 75 fires again.
    assert_eq!(check_thresholds(76, true, &mut last, &T), vec![75]);
    assert_eq!(last, 75);
    // Session reset to 3%: re-arm to 0.
    assert!(check_thresholds(3, true, &mut last, &T).is_empty());
    assert_eq!(last, 0);
    // And everything below can fire again.
    assert_eq!(check_thresholds(55, true, &mut last, &T), vec![25, 50]);
}

#[test]
fn disabled_returns_nothing_and_keeps_last() {
    let mut last = 75;
    assert!(check_thresholds(95, false, &mut last, &T).is_empty());
    assert_eq!(last, 75);
    // No re-arm either while disabled.
    assert!(check_thresholds(10, false, &mut last, &T).is_empty());
    assert_eq!(last, 75);
}

#[test]
fn custom_threshold_lists() {
    let mut last = 0;
    assert_eq!(check_thresholds(85, true, &mut last, &[80, 95]), vec![80]);
    assert_eq!(last, 80);
    assert_eq!(check_thresholds(99, true, &mut last, &[80, 95]), vec![95]);
    assert!(check_thresholds(70, true, &mut last, &[80, 95]).is_empty());
    assert_eq!(last, 0);

    // Unsorted input behaves like the sorted list.
    let mut last = 0;
    assert_eq!(
        check_thresholds(60, true, &mut last, &[50, 10, 30]),
        vec![10, 30, 50]
    );
    assert_eq!(last, 50);

    // Empty list: nothing fires, last re-arms to 0 if above percent.
    let mut last = 40;
    assert!(check_thresholds(20, true, &mut last, &[]).is_empty());
    assert_eq!(last, 0);
}

#[test]
fn toast_texts() {
    let t = usage_toast(78, HeadlineKind::Session);
    assert_eq!(t.title, "Claude Usage Alert");
    assert_eq!(t.body, "You've reached 78% of your 5-hour session limit");
    let t = usage_toast(51, HeadlineKind::Weekly);
    assert_eq!(t.body, "You've reached 51% of your weekly limit");

    let t = per_limit_toast(90, "weekly Sonnet");
    assert_eq!(t.title, "Claude Usage Alert");
    assert_eq!(t.body, "You've reached 90% of your weekly Sonnet limit");

    let t = test_toast();
    assert_eq!(t.title, "Claude Usage Alert");
    assert_eq!(
        t.body,
        "Test notification - You've reached 75% of your 5-hour session limit"
    );

    let t = cookie_expired_toast();
    assert_eq!(t.title, "Claude cookie expired");
    assert_eq!(
        t.body,
        "Usage can't update until you paste a new session cookie. Click to open ClaudeUsageBar."
    );

    let t = first_fetch_toast(12, HeadlineKind::Session);
    assert_eq!(t.title, "ClaudeUsageBar is running");
    assert_eq!(
        t.body,
        "Session at 12% — the icon is in the system tray. Pin it to the taskbar to keep it visible."
    );
    let t = first_fetch_toast(40, HeadlineKind::Weekly);
    assert_eq!(
        t.body,
        "Weekly usage at 40% — the icon is in the system tray. Pin it to the taskbar to keep it visible."
    );
}
