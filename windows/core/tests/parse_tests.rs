//! Fixture-driven tests for `cub_core::parse`.
//!
//! Fixtures in `tests/fixtures/` are synthetic: realistic claude.ai shapes with
//! made-up ids, no real emails, cookies or tokens.

use chrono::{DateTime, TimeZone, Utc};
use serde_json::{json, Value};

use cub_core::model::{Limit, OverageData, PrepaidCredits, ResetGrant, SessionCredits};
use cub_core::parse::{
    org_id_from_cookie, parse_bootstrap, parse_date, parse_limit_resets, parse_overage,
    parse_prepaid, parse_usage, ParseError,
};

fn fixture(text: &str) -> Value {
    serde_json::from_str(text).expect("fixture is valid JSON")
}

fn utc(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, mo, d, h, mi, s).unwrap()
}

/// Fixed "now" for the reset-grant fixture.
fn now() -> DateTime<Utc> {
    utc(2026, 12, 8, 12, 0, 0)
}

// ------------------------------------------------------------------ dates

#[test]
fn date_with_and_without_fraction_and_offsets() {
    assert_eq!(
        parse_date("2026-12-08T15:00:00Z"),
        Some(utc(2026, 12, 8, 15, 0, 0))
    );
    assert_eq!(
        parse_date("2026-12-08T15:00:00.123456+00:00").map(|d| d.timestamp_subsec_micros()),
        Some(123_456)
    );
    assert_eq!(
        parse_date("2026-12-08T17:00:00+02:00"),
        Some(utc(2026, 12, 8, 15, 0, 0))
    );
    assert_eq!(
        parse_date("2026-12-08T10:00:00.5-05:00").map(|d| d.timestamp_millis()),
        Some(utc(2026, 12, 8, 15, 0, 0).timestamp_millis() + 500)
    );
    assert_eq!(
        parse_date(" 2026-12-08T15:00:00Z "),
        Some(utc(2026, 12, 8, 15, 0, 0))
    );
}

#[test]
fn date_rejects_garbage_and_zoneless() {
    assert_eq!(parse_date(""), None);
    assert_eq!(parse_date("tomorrow"), None);
    assert_eq!(parse_date("2026-12-08"), None);
    assert_eq!(parse_date("2026-12-08T15:00:00"), None);
    assert_eq!(parse_date("2026-13-40T15:00:00Z"), None);
}

// ------------------------------------------------------------------ org id

#[test]
fn org_id_from_cookie_finds_last_active_org() {
    let cookie = "sessionKey=sk-test-000; lastActiveOrg=org-abc-123 ; anthropic-device-id=dev-1";
    assert_eq!(org_id_from_cookie(cookie), Some("org-abc-123".into()));
    assert_eq!(
        org_id_from_cookie("lastActiveOrg=first;lastActiveOrg=second"),
        Some("first".into())
    );
}

#[test]
fn org_id_from_cookie_none_when_missing_or_empty() {
    assert_eq!(org_id_from_cookie(""), None);
    assert_eq!(org_id_from_cookie("sessionKey=sk-test-000"), None);
    assert_eq!(org_id_from_cookie("sessionKey=x; lastActiveOrg="), None);
    assert_eq!(org_id_from_cookie("sessionKey=x; lastActiveOrg=  ;"), None);
    // Prefix must match exactly; a look-alike key is ignored.
    assert_eq!(org_id_from_cookie("xlastActiveOrg=nope"), None);
}

#[test]
fn bootstrap_fixture() {
    let v = fixture(include_str!("fixtures/bootstrap.json"));
    assert_eq!(
        parse_bootstrap(&v),
        Some("11111111-2222-4333-8444-555555555555".into())
    );
}

#[test]
fn bootstrap_edge_cases() {
    assert_eq!(parse_bootstrap(&json!([])), None);
    assert_eq!(parse_bootstrap(&json!({})), None);
    assert_eq!(parse_bootstrap(&json!({"account": null})), None);
    assert_eq!(
        parse_bootstrap(&json!({"account": {"lastActiveOrgId": 42}})),
        None
    );
    assert_eq!(
        parse_bootstrap(&json!({"account": {"lastActiveOrgId": ""}})),
        None
    );
}

// ------------------------------------------------------------------ usage

#[test]
fn usage_free_plan() {
    let u = parse_usage(&fixture(include_str!("fixtures/usage_free.json"))).unwrap();
    let session = u.session.expect("session present");
    assert_eq!(session.utilization, 12);
    assert_eq!(
        session.resets_at.map(|d| d.timestamp()),
        Some(utc(2026, 12, 8, 15, 0, 0).timestamp())
    );
    assert_eq!(
        u.weekly,
        Limit {
            utilization: 3,
            resets_at: Some(utc(2026, 12, 12, 8, 0, 0))
        }
    );
    assert_eq!(u.weekly_sonnet, None);
    assert_eq!(u.weekly_fable, None);
    assert_eq!(u.session_credits, None);
}

#[test]
fn usage_pro_plan_with_sonnet() {
    let u = parse_usage(&fixture(include_str!("fixtures/usage_pro.json"))).unwrap();
    assert_eq!(u.session.as_ref().map(|s| s.utilization), Some(47));
    assert_eq!(u.weekly.utilization, 68);
    assert_eq!(
        u.weekly_sonnet,
        Some(Limit {
            utilization: 21,
            resets_at: Some(utc(2026, 12, 11, 9, 0, 0))
        })
    );
    // `limits[]` has no Fable entry.
    assert_eq!(u.weekly_fable, None);
    // `limit_dollars: 0` hides the session-credits row.
    assert_eq!(u.session_credits, None);
}

#[test]
fn usage_max_plan_with_fable_and_credits() {
    let u = parse_usage(&fixture(include_str!("fixtures/usage_max.json"))).unwrap();
    assert_eq!(u.session.as_ref().map(|s| s.utilization), Some(93));
    assert_eq!(u.weekly.utilization, 55);
    assert_eq!(u.weekly_sonnet.as_ref().map(|s| s.utilization), Some(34));
    // First Fable entry wins; its +01:00 reset is normalised to UTC.
    assert_eq!(
        u.weekly_fable,
        Some(Limit {
            utilization: 61,
            resets_at: Some(utc(2026, 12, 10, 17, 0, 0))
        })
    );
    assert_eq!(
        u.session_credits,
        Some(SessionCredits {
            used: 12.75,
            limit: 50.0,
            resets_at: Some(utc(2026, 12, 31, 0, 0, 0))
        })
    );
}

#[test]
fn usage_without_five_hour_has_no_session() {
    let u = parse_usage(&fixture(include_str!("fixtures/usage_no_five_hour.json"))).unwrap();
    assert_eq!(u.session, None);
    assert_eq!(u.weekly.utilization, 72);
    assert_eq!(u.headline().percent, 72);
}

#[test]
fn usage_float_values_truncate_toward_zero() {
    let u = parse_usage(&fixture(include_str!("fixtures/usage_float_values.json"))).unwrap();
    assert_eq!(
        u.session,
        Some(Limit {
            utilization: 99,
            resets_at: Some(utc(2026, 12, 8, 15, 0, 0))
        })
    );
    assert_eq!(u.weekly.utilization, 0);
    assert_eq!(
        u.weekly.resets_at.map(|d| d.timestamp_millis()),
        Some(utc(2026, 12, 12, 8, 0, 0).timestamp_millis() + 500)
    );
    assert_eq!(
        u.weekly_sonnet,
        Some(Limit {
            utilization: 142,
            resets_at: None
        })
    );
    assert_eq!(
        u.weekly_fable,
        Some(Limit {
            utilization: 33,
            resets_at: Some(utc(2026, 12, 12, 13, 0, 0))
        })
    );
    assert_eq!(
        u.session_credits,
        Some(SessionCredits {
            used: 3.0,
            limit: 25.5,
            resets_at: None
        })
    );
}

#[test]
fn usage_non_object_body_is_an_error() {
    for v in [
        json!(null),
        json!([]),
        json!("usage"),
        json!(42),
        json!(true),
    ] {
        assert_eq!(parse_usage(&v), Err(ParseError::NotAnObject), "{v}");
    }
}

#[test]
fn usage_empty_object_gives_defaults() {
    let u = parse_usage(&json!({})).unwrap();
    assert_eq!(u.session, None);
    assert_eq!(u.weekly, Limit::default());
    assert_eq!(u.weekly_sonnet, None);
    assert_eq!(u.weekly_fable, None);
    assert_eq!(u.session_credits, None);
}

#[test]
fn usage_wrong_types_hide_rows_without_failing() {
    let v = json!({
        "five_hour": "soon",
        "seven_day": [1, 2, 3],
        "seven_day_sonnet": 50,
        "limits": {"not": "an array"},
        "iguana_necktie": {"limit_dollars": "50", "used_dollars": 1}
    });
    let u = parse_usage(&v).unwrap();
    assert_eq!(u.session, None);
    assert_eq!(u.weekly, Limit::default());
    assert_eq!(u.weekly_sonnet, None);
    assert_eq!(u.weekly_fable, None);
    assert_eq!(u.session_credits, None);
}

#[test]
fn usage_odd_fields_inside_present_objects() {
    let v = json!({
        "five_hour": {"utilization": "47", "resets_at": 12345},
        "seven_day": {"utilization": true, "resets_at": "not a date"},
        "seven_day_sonnet": {},
        "limits": [
            "junk",
            null,
            {"scope": {"model": {"display_name": "fable"}}, "percent": 5},
            {"scope": {"model": {"display_name": "Fable"}}, "percent": "9"}
        ],
        "iguana_necktie": {"limit_dollars": 10, "used_dollars": "x", "resets_at": "bad"}
    });
    let u = parse_usage(&v).unwrap();
    // Present object with unusable fields: row stays, values default.
    assert_eq!(u.session, Some(Limit::default()));
    assert_eq!(u.weekly, Limit::default());
    assert_eq!(u.weekly_sonnet, Some(Limit::default()));
    // Case-sensitive match; non-object entries skipped; bad percent → 0.
    assert_eq!(u.weekly_fable, Some(Limit::default()));
    assert_eq!(
        u.session_credits,
        Some(SessionCredits {
            used: 0.0,
            limit: 10.0,
            resets_at: None
        })
    );
}

#[test]
fn usage_negative_and_huge_numbers() {
    let v = json!({
        "five_hour": {"utilization": -0.9},
        "seven_day": {"utilization": 1e30},
        "seven_day_sonnet": {"utilization": 18446744073709551615u64},
        "iguana_necktie": {"limit_dollars": -5}
    });
    let u = parse_usage(&v).unwrap();
    assert_eq!(u.session.map(|s| s.utilization), Some(0));
    assert_eq!(u.weekly.utilization, i64::MAX);
    assert_eq!(u.weekly_sonnet.map(|s| s.utilization), Some(i64::MAX));
    assert_eq!(u.session_credits, None);
}

// ------------------------------------------------------------------ overage

#[test]
fn overage_with_spend_fixture() {
    let o = parse_overage(&fixture(include_str!("fixtures/overage_with_spend.json")));
    assert_eq!(
        o,
        OverageData {
            spent_minor: 1234,
            limit_minor: 5000,
            currency: "EUR".into(),
            resets_at: Some(utc(2027, 1, 1, 0, 0, 0)),
        }
    );
}

#[test]
fn overage_none_fixture_defaults() {
    let o = parse_overage(&fixture(include_str!("fixtures/overage_none.json")));
    assert_eq!(
        o,
        OverageData {
            spent_minor: 0,
            limit_minor: 0,
            currency: "USD".into(),
            resets_at: None,
        }
    );
}

#[test]
fn overage_odd_types() {
    let o = parse_overage(&json!({
        "used_credits": 99.9,
        "monthly_credit_limit": "5000",
        "currency": 840,
        "disabled_until": "2027-01-01T00:00:00Z"
    }));
    assert_eq!(o.spent_minor, 99);
    assert_eq!(o.limit_minor, 0);
    assert_eq!(o.currency, "USD");
    assert_eq!(o.resets_at, Some(utc(2027, 1, 1, 0, 0, 0)));

    let o = parse_overage(&json!("nope"));
    assert_eq!(o.currency, "USD");
    assert_eq!(o.spent_minor, 0);
}

// ------------------------------------------------------------------ prepaid

#[test]
fn prepaid_amount_wins_over_tranches() {
    let p = parse_prepaid(&fixture(include_str!("fixtures/prepaid_amount.json")));
    assert_eq!(
        p,
        PrepaidCredits {
            amount_minor: 2500,
            currency: Some("USD".into()),
        }
    );
}

#[test]
fn prepaid_sums_tranches_when_no_amount() {
    let p = parse_prepaid(&fixture(include_str!("fixtures/prepaid_tranches.json")));
    // 400 + 250 (250.9 truncated) + 0 (missing) + 1500 + 0 (string); junk entry skipped.
    assert_eq!(
        p,
        PrepaidCredits {
            amount_minor: 2150,
            currency: Some("GBP".into()),
        }
    );
}

#[test]
fn prepaid_edge_cases() {
    assert_eq!(parse_prepaid(&json!({})), PrepaidCredits::default());
    assert_eq!(parse_prepaid(&json!(null)), PrepaidCredits::default());
    // Zero amount is still numeric, so tranches are not consulted.
    let p = parse_prepaid(&json!({
        "amount": 0,
        "tranches": [{"remaining_amount_minor_units": 100}]
    }));
    assert_eq!(p.amount_minor, 0);
    // Non-numeric amount falls back to tranches; bad currency is None.
    let p = parse_prepaid(&json!({
        "amount": "12",
        "currency": "",
        "promo_tranches": [{"remaining_amount_minor_units": 7}]
    }));
    assert_eq!(
        p,
        PrepaidCredits {
            amount_minor: 7,
            currency: None,
        }
    );
}

// ------------------------------------------------------------------ resets

#[test]
fn resets_fixture_keeps_only_usable_grants() {
    let v = fixture(include_str!("fixtures/resets_cedar_ember.json"));
    let grants = parse_limit_resets(v.get("cedar_ember"), now());
    assert_eq!(
        grants,
        vec![
            ResetGrant {
                title: "Holiday reset".into(),
                count: 2,
                expires_at: Some(utc(2026, 12, 31, 23, 59, 59)),
            },
            ResetGrant {
                title: "Usage-limit reset".into(),
                count: 1,
                expires_at: Some(utc(2027, 1, 15, 0, 0, 0)),
            },
        ]
    );
}

#[test]
fn resets_require_eligible_true() {
    let ends = "2027-01-01T00:00:00Z";
    let grant = json!([{"resets_left": 1, "ends_at": ends}]);
    for eligible in [json!(false), json!("true"), json!(1), json!(null)] {
        let v = json!({"eligible": eligible, "grants": grant});
        assert!(parse_limit_resets(Some(&v), now()).is_empty(), "{eligible}");
    }
    let v = json!({"grants": grant});
    assert!(parse_limit_resets(Some(&v), now()).is_empty());
    let v = json!({"eligible": true, "grants": grant});
    assert_eq!(parse_limit_resets(Some(&v), now()).len(), 1);
}

#[test]
fn resets_missing_or_odd_container() {
    assert!(parse_limit_resets(None, now()).is_empty());
    assert!(parse_limit_resets(Some(&json!(null)), now()).is_empty());
    assert!(parse_limit_resets(Some(&json!([])), now()).is_empty());
    assert!(parse_limit_resets(Some(&json!({"eligible": true})), now()).is_empty());
    assert!(parse_limit_resets(Some(&json!({"eligible": true, "grants": {}})), now()).is_empty());
}

#[test]
fn resets_boundaries_and_odd_grant_fields() {
    let n = now();
    let v = json!({
        "eligible": true,
        "grants": [
            // ends exactly now → expired (needs now < ends_at)
            {"resets_left": 1, "ends_at": "2026-12-08T12:00:00Z"},
            // starts exactly now → usable (skip only when starts_at > now)
            {"resets_left": 1, "starts_at": "2026-12-08T12:00:00Z",
             "ends_at": "2026-12-09T00:00:00Z", "label": "Starts now"},
            // unparseable starts_at is ignored
            {"resets_left": 2.7, "starts_at": "whenever",
             "ends_at": "2026-12-09T00:00:00Z", "label": ""},
            // paused must be the boolean true to skip
            {"resets_left": 1, "paused": "true", "ends_at": "2026-12-09T00:00:00Z",
             "label": 5},
            // negative / non-numeric counts are skipped
            {"resets_left": -1, "ends_at": "2026-12-09T00:00:00Z"},
            {"resets_left": "3", "ends_at": "2026-12-09T00:00:00Z"},
            // unparseable ends_at is skipped
            {"resets_left": 1, "ends_at": "never"},
            "junk"
        ]
    });
    let grants = parse_limit_resets(Some(&v), n);
    let titles: Vec<_> = grants.iter().map(|g| (g.title.as_str(), g.count)).collect();
    assert_eq!(
        titles,
        vec![
            ("Starts now", 1),
            ("Usage-limit reset", 2),
            ("Usage-limit reset", 1),
        ]
    );
}
