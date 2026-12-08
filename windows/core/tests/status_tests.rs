//! Status parsing and filtering, against recorded (`status_summary_live.json`) and
//! synthetic summaries.

use chrono::{TimeZone, Utc};
use cub_core::status::*;
use serde_json::{json, Value};

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

fn summary(name: &str) -> StatusSummary {
    parse_summary(&fixture(name)).expect("summary parses")
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

const GOV: &str = "0scnb50nvy53";
const CLAUDE_AI: &str = "rwppv331jlwc";
const CODE: &str = "yyzkbfz2thpt";
const API: &str = "k8w3r06qmzrp";
const CONSOLE: &str = "0qbwn08sd68x";

// ---------- parse_summary ----------

#[test]
fn parse_live_all_operational() {
    let s = summary("status_summary_live.json");
    assert_eq!(s.indicator, "none");
    assert_eq!(s.description, "All Systems Operational");
    assert!(s.incidents.is_empty());
    assert_eq!(s.components.len(), 10);
    assert_eq!(s.components[0].id, CLAUDE_AI);
    assert_eq!(s.components[0].name, "claude.ai");
    assert!(s.components.iter().all(|c| c.status == "operational"));
    assert!(s
        .components
        .iter()
        .any(|c| c.name == "Claude for Government"));
}

#[test]
fn parse_none_when_indicator_or_description_missing() {
    assert!(parse_summary(&json!({})).is_none());
    assert!(parse_summary(&json!({"status": {"description": "x"}})).is_none());
    assert!(parse_summary(&json!({"status": {"indicator": "none"}})).is_none());
    assert!(parse_summary(&json!({"status": {"indicator": 1, "description": "x"}})).is_none());
    let min =
        parse_summary(&json!({"status": {"indicator": "none", "description": "ok"}})).unwrap();
    assert!(min.incidents.is_empty() && min.components.is_empty());
}

#[test]
fn parse_incidents_drops_resolved_and_reads_first_update() {
    let s = summary("status_incident.json");
    let got: Vec<&str> = s.incidents.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(got, ["inc-active-1", "inc-general", "inc-gov"]);

    let a = &s.incidents[0];
    assert_eq!(a.status, "identified");
    assert_eq!(
        a.latest_update,
        "We have identified the cause and are rolling out a fix."
    );
    let expected =
        Utc.with_ymd_and_hms(2026, 12, 8, 9, 55, 12).unwrap() + chrono::Duration::milliseconds(345);
    assert_eq!(a.updated_at, Some(expected));
    assert_eq!(a.component_ids, ids(&[CLAUDE_AI, CODE]));

    // No updates: empty body, falls back to incident updated_at (no fractional seconds).
    let g = &s.incidents[1];
    assert_eq!(g.latest_update, "");
    assert_eq!(
        g.updated_at,
        Some(Utc.with_ymd_and_hms(2026, 12, 8, 8, 45, 0).unwrap())
    );
    assert!(g.component_ids.is_empty());
}

#[test]
fn parse_skips_malformed_entries_and_postmortem() {
    let v = json!({
        "status": {"indicator": "minor", "description": "d"},
        "incidents": [
            {"id": "a", "name": "n", "status": "postmortem"},
            {"id": "b", "status": "investigating"},
            {"id": "c", "name": "n", "status": "investigating", "updated_at": "garbage"}
        ],
        "components": [
            {"id": "x", "name": "X"},
            {"id": "y", "name": "Y", "status": "operational"}
        ]
    });
    let s = parse_summary(&v).unwrap();
    assert_eq!(s.incidents.len(), 1);
    assert_eq!(s.incidents[0].id, "c");
    assert_eq!(s.incidents[0].updated_at, None);
    assert_eq!(s.components.len(), 1);
    assert_eq!(s.components[0].id, "y");
}

// ---------- seed / severity / effective ----------

#[test]
fn seed_excludes_government_case_insensitive() {
    let s = summary("status_summary_live.json");
    let seeded = seed_tracked_ids(&s.components);
    assert_eq!(seeded.len(), 9);
    assert!(!seeded.contains(&GOV.to_string()));

    let comps = vec![
        Component {
            id: "a".into(),
            name: "claude for GOVERNMENT".into(),
            status: "operational".into(),
        },
        Component {
            id: "b".into(),
            name: "Claude Code".into(),
            status: "operational".into(),
        },
    ];
    assert_eq!(seed_tracked_ids(&comps), ids(&["b"]));
    // Built-in seeds match the built-in default.
    assert_eq!(
        seed_tracked_ids(&default_components()),
        default_tracked_ids()
    );
}

#[test]
fn severity_table() {
    assert_eq!(severity("operational"), 0);
    assert_eq!(severity("under_maintenance"), 1);
    assert_eq!(severity("degraded_performance"), 1);
    assert_eq!(severity("partial_outage"), 2);
    assert_eq!(severity("major_outage"), 3);
    assert_eq!(severity("something_new"), 0);
}

#[test]
fn effective_indicator_over_tracked_only() {
    let s = summary("status_incident.json");
    let tracked = seed_tracked_ids(&s.components);
    assert_eq!(effective_indicator(&s.components, &tracked), "major");
    assert_eq!(effective_indicator(&s.components, &ids(&[CODE])), "minor");
    assert_eq!(effective_indicator(&s.components, &ids(&[API])), "none");
    assert_eq!(effective_indicator(&s.components, &[]), "none");

    let u = summary("status_major_untracked_only.json");
    assert_eq!(
        effective_indicator(&u.components, &seed_tracked_ids(&u.components)),
        "none"
    );
    assert_eq!(effective_indicator(&u.components, &ids(&[GOV])), "critical");
}

// ---------- build_view ----------

#[test]
fn build_view_none_without_summary() {
    assert!(build_view(None, &default_tracked_ids(), None).is_none());
}

#[test]
fn build_view_live_no_issue() {
    let s = summary("status_summary_live.json");
    let tracked = seed_tracked_ids(&s.components);
    let at = Utc.with_ymd_and_hms(2026, 12, 8, 3, 30, 0).unwrap();
    let v = build_view(Some(&s), &tracked, Some(at)).unwrap();
    assert_eq!(v.effective_indicator, "none");
    assert_eq!(v.description, "All Systems Operational");
    assert!(!v.has_issue);
    assert!(v.incidents.is_empty() && v.affected.is_empty());
    assert_eq!(v.last_updated, Some(at));
    assert_eq!(v.components.len(), s.components.len());
    for (cv, c) in v.components.iter().zip(&s.components) {
        assert_eq!(cv.id, c.id);
        assert_eq!(cv.tracked, c.id != GOV);
    }
}

#[test]
fn build_view_active_incident() {
    let s = summary("status_incident.json");
    let tracked = seed_tracked_ids(&s.components);
    let v = build_view(Some(&s), &tracked, None).unwrap();
    assert_eq!(v.effective_indicator, "major");
    assert!(v.has_issue);
    // Gov-only incident filtered out; component-less incident kept.
    let inc: Vec<&str> = v.incidents.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(inc, ["inc-active-1", "inc-general"]);
    let aff: Vec<&str> = v.affected.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(aff, [CLAUDE_AI, CODE]);

    // Tracking only Code: incident still touches it, affected narrows.
    let v = build_view(Some(&s), &ids(&[CODE]), None).unwrap();
    assert_eq!(v.effective_indicator, "minor");
    assert_eq!(v.incidents.len(), 2);
    assert_eq!(v.affected.len(), 1);
    assert!(v.has_issue);

    // Tracking only an operational component: effective none → no issue even though
    // the component-less incident is still listed.
    let v = build_view(Some(&s), &ids(&[API]), None).unwrap();
    assert_eq!(v.effective_indicator, "none");
    assert_eq!(v.incidents.len(), 1);
    assert!(v.affected.is_empty());
    assert!(!v.has_issue);
}

#[test]
fn build_view_degraded_without_incident() {
    let s = summary("status_degraded_no_incident.json");
    let v = build_view(Some(&s), &seed_tracked_ids(&s.components), None).unwrap();
    assert_eq!(v.effective_indicator, "minor");
    assert!(v.incidents.is_empty());
    assert_eq!(v.affected.len(), 1);
    assert_eq!(v.affected[0].id, API);
    assert!(v.has_issue);
}

#[test]
fn build_view_maintenance() {
    let s = summary("status_maintenance.json");
    assert_eq!(s.indicator, "maintenance");
    let v = build_view(Some(&s), &seed_tracked_ids(&s.components), None).unwrap();
    assert_eq!(v.effective_indicator, "minor");
    assert_eq!(v.affected.len(), 1);
    assert_eq!(v.affected[0].id, CONSOLE);
    assert_eq!(v.affected[0].status, "under_maintenance");
    assert!(v.has_issue);
}

#[test]
fn build_view_outage_on_untracked_only() {
    let s = summary("status_major_untracked_only.json");
    assert_eq!(s.indicator, "critical");
    let v = build_view(Some(&s), &seed_tracked_ids(&s.components), None).unwrap();
    assert_eq!(v.effective_indicator, "none");
    assert!(v.incidents.is_empty());
    assert!(v.affected.is_empty());
    assert!(!v.has_issue);
    assert!(!v.components.iter().find(|c| c.id == GOV).unwrap().tracked);
}

#[test]
fn build_view_falls_back_to_default_components() {
    let s = parse_summary(&json!({"status": {"indicator": "none", "description": "ok"}})).unwrap();
    let v = build_view(Some(&s), &default_tracked_ids(), None).unwrap();
    let got: Vec<&str> = v.components.iter().map(|c| c.id.as_str()).collect();
    let want: Vec<String> = default_components().into_iter().map(|c| c.id).collect();
    assert_eq!(got, want);
    assert!(v
        .components
        .iter()
        .all(|c| c.tracked == (c.id != "c-claude-gov")));
    assert_eq!(v.effective_indicator, "none");
    assert!(!v.has_issue);
}

// ---------- transition_toast ----------

#[test]
fn transition_toast_rules() {
    // First fetch of this run: never.
    assert!(transition_toast(true, Some("none"), "major", "Partial System Outage", true).is_none());
    // No previous value: never.
    assert!(transition_toast(false, None, "major", "Partial System Outage", true).is_none());
    // Unchanged: never.
    assert!(
        transition_toast(false, Some("major"), "major", "Partial System Outage", true).is_none()
    );
    // Alerts off: never.
    assert!(
        transition_toast(false, Some("none"), "major", "Partial System Outage", false).is_none()
    );

    let t = transition_toast(false, Some("none"), "major", "Partial System Outage", true).unwrap();
    assert_eq!(t.title, "Claude status: Partial System Outage");
    assert_eq!(t.body, "Visit status.claude.com for details");

    let t = transition_toast(false, Some("minor"), "major", "Partial System Outage", true).unwrap();
    assert_eq!(t.title, "Claude status: Partial System Outage");

    let t = transition_toast(
        false,
        Some("critical"),
        "none",
        "All Systems Operational",
        true,
    )
    .unwrap();
    assert_eq!(t.title, "Claude is back online");
    assert_eq!(t.body, "All systems operational");
}
