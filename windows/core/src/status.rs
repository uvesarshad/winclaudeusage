//! Anthropic service status (status.claude.com summary) and tracked-component rules.
//!
//! FROZEN CONTRACT (wave 0): the types and function signatures below.
//! Behaviour source of truth: `StatusManager` in app/ClaudeUsageBar.swift.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SUMMARY_URL: &str = "https://status.claude.com/api/v2/summary.json";
pub const STATUS_PAGE_URL: &str = "https://status.claude.com";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Incident {
    pub id: String,
    pub name: String,
    /// investigating | identified | monitoring (resolved/postmortem are dropped)
    pub status: String,
    pub latest_update: String,
    pub updated_at: Option<DateTime<Utc>>,
    pub component_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub id: String,
    pub name: String,
    /// operational | degraded_performance | partial_outage | major_outage | under_maintenance
    pub status: String,
}

/// Parsed summary.json.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusSummary {
    /// Raw global indicator: none | minor | major | critical.
    pub indicator: String,
    pub description: String,
    pub incidents: Vec<Incident>,
    pub components: Vec<Component>,
}

/// A component as shown in Settings > tracked services.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentView {
    pub id: String,
    pub name: String,
    pub status: String,
    pub tracked: bool,
}

/// What the UI renders for status. All filtering is done here, not in the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusView {
    /// Effective indicator over tracked components only.
    pub effective_indicator: String,
    pub description: String,
    /// Incidents touching a tracked component (or naming no component).
    pub incidents: Vec<Incident>,
    /// Tracked components that are not operational.
    pub affected: Vec<Component>,
    /// All known components with their tracked flag, in summary order.
    pub components: Vec<ComponentView>,
    /// `effective != "none" && (!incidents.is_empty() || !affected.is_empty())`.
    pub has_issue: bool,
    pub last_updated: Option<DateTime<Utc>>,
}

/// A toast the app should show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub title: String,
    pub body: String,
}

/// Built-in component list used before the first real fetch (macOS `defaultTrackedComponents`).
pub fn default_components() -> Vec<Component> {
    [
        ("c-claude-ai", "claude.ai"),
        ("c-claude-console", "Claude Console (platform.claude.com)"),
        ("c-claude-api", "Claude API (api.anthropic.com)"),
        ("c-claude-code", "Claude Code"),
        ("c-claude-cowork", "Claude Cowork"),
        ("c-claude-gov", "Claude for Government"),
    ]
    .iter()
    .map(|(id, name)| Component {
        id: id.to_string(),
        name: name.to_string(),
        status: "operational".into(),
    })
    .collect()
}

/// Default tracked ids for the built-in list: all but `c-claude-gov`.
pub fn default_tracked_ids() -> Vec<String> {
    default_components()
        .into_iter()
        .map(|c| c.id)
        .filter(|id| id != "c-claude-gov")
        .collect()
}

/// Parse summary.json. `None` when `status.indicator` / `status.description` are missing.
///
/// Port of macOS `StatusManager.parse`:
/// - incidents missing `id`/`name`/`status` are skipped; `resolved` and `postmortem`
///   incidents are dropped;
/// - `latest_update` is the body of the *first* `incident_updates` entry (Statuspage
///   lists newest first), or `""`;
/// - `updated_at` is that first update's `created_at`, falling back to the incident's
///   `updated_at`; RFC 3339 with or without fractional seconds, unparseable → `None`;
/// - components missing `id`/`name`/`status` are skipped (group rows are kept, as on macOS).
pub fn parse_summary(json: &Value) -> Option<StatusSummary> {
    let status = json.get("status")?;
    let indicator = str_field(status, "indicator")?;
    let description = str_field(status, "description")?;

    let incidents = json
        .get("incidents")
        .and_then(Value::as_array)
        .map(|raw| raw.iter().filter_map(parse_incident).collect())
        .unwrap_or_default();

    let components = json
        .get("components")
        .and_then(Value::as_array)
        .map(|raw| {
            raw.iter()
                .filter_map(|c| {
                    Some(Component {
                        id: str_field(c, "id")?,
                        name: str_field(c, "name")?,
                        status: str_field(c, "status")?,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    Some(StatusSummary {
        indicator,
        description,
        incidents,
        components,
    })
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_string)
}

fn parse_incident(inc: &Value) -> Option<Incident> {
    let id = str_field(inc, "id")?;
    let name = str_field(inc, "name")?;
    let status = str_field(inc, "status")?;
    if status == "resolved" || status == "postmortem" {
        return None;
    }
    let first_update = inc
        .get("incident_updates")
        .and_then(Value::as_array)
        .and_then(|u| u.first());
    let latest_update = first_update
        .and_then(|u| str_field(u, "body"))
        .unwrap_or_default();
    let updated_at = first_update
        .and_then(|u| str_field(u, "created_at"))
        .or_else(|| str_field(inc, "updated_at"))
        .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
        .map(|d| d.with_timezone(&Utc));
    let component_ids = inc
        .get("components")
        .and_then(Value::as_array)
        .map(|cs| cs.iter().filter_map(|c| str_field(c, "id")).collect())
        .unwrap_or_default();
    Some(Incident {
        id,
        name,
        status,
        latest_update,
        updated_at,
        component_ids,
    })
}

/// Tracked ids seeded on the first real fetch: every component whose name does not
/// contain "Government" (case-insensitive).
pub fn seed_tracked_ids(components: &[Component]) -> Vec<String> {
    components
        .iter()
        .filter(|c| !c.name.to_lowercase().contains("government"))
        .map(|c| c.id.clone())
        .collect()
}

/// 0 operational/unknown, 1 degraded or maintenance, 2 partial, 3 major.
pub fn severity(component_status: &str) -> u8 {
    match component_status {
        "under_maintenance" | "degraded_performance" => 1,
        "partial_outage" => 2,
        "major_outage" => 3,
        _ => 0,
    }
}

/// Max severity over tracked components → none | minor | major | critical.
///
/// Deliberately ignores the raw global `status.indicator`: an outage on an untracked
/// component (e.g. Claude for Government) yields "none", and maintenance on a tracked
/// one yields "minor".
pub fn effective_indicator(components: &[Component], tracked: &[String]) -> String {
    let max = components
        .iter()
        .filter(|c| tracked.contains(&c.id))
        .map(|c| severity(&c.status))
        .max()
        .unwrap_or(0);
    match max {
        0 => "none",
        1 => "minor",
        2 => "major",
        _ => "critical",
    }
    .to_string()
}

/// Build the UI view. `None` when `summary` is `None`: status is only shown after a
/// real fetch (macOS `hasFetched`). `components` falls back to `default_components()`
/// when the summary has no components.
///
/// `affected` comes from that same list, so with the built-in fallback (all
/// operational) it is always empty, matching macOS.
pub fn build_view(
    summary: Option<&StatusSummary>,
    tracked: &[String],
    last_updated: Option<DateTime<Utc>>,
) -> Option<StatusView> {
    let summary = summary?;
    let components = if summary.components.is_empty() {
        default_components()
    } else {
        summary.components.clone()
    };
    let is_tracked = |id: &String| tracked.contains(id);

    let effective = effective_indicator(&components, tracked);
    let incidents: Vec<Incident> = summary
        .incidents
        .iter()
        .filter(|i| i.component_ids.is_empty() || i.component_ids.iter().any(is_tracked))
        .cloned()
        .collect();
    let affected: Vec<Component> = components
        .iter()
        .filter(|c| c.status != "operational" && is_tracked(&c.id))
        .cloned()
        .collect();
    let has_issue = effective != "none" && (!incidents.is_empty() || !affected.is_empty());
    let component_views = components
        .iter()
        .map(|c| ComponentView {
            id: c.id.clone(),
            name: c.name.clone(),
            status: c.status.clone(),
            tracked: is_tracked(&c.id),
        })
        .collect();

    Some(StatusView {
        effective_indicator: effective,
        description: summary.description.clone(),
        incidents,
        affected,
        components: component_views,
        has_issue,
        last_updated,
    })
}

/// Status-change toast: only when this is not the first fetch of this run, a
/// previous effective indicator exists, it differs, and status alerts are on.
/// "none" → "Claude is back online" / "All systems operational";
/// otherwise "Claude status: {description}" / "Visit status.claude.com for details".
///
/// `description` is the raw global summary description (as on macOS), so the title can
/// name a global state even when only the tracked subset changed. The body says
/// status.claude.com (macOS still says status.anthropic.com, which now redirects).
pub fn transition_toast(
    is_first_fetch_this_run: bool,
    previous: Option<&str>,
    effective: &str,
    description: &str,
    alerts_enabled: bool,
) -> Option<Toast> {
    if is_first_fetch_this_run || !alerts_enabled {
        return None;
    }
    if previous? == effective {
        return None;
    }
    Some(if effective == "none" {
        Toast {
            title: "Claude is back online".into(),
            body: "All systems operational".into(),
        }
    } else {
        Toast {
            title: format!("Claude status: {description}"),
            body: "Visit status.claude.com for details".into(),
        }
    })
}
