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
pub fn parse_summary(_json: &Value) -> Option<StatusSummary> {
    todo!("wave 1: status")
}

/// Tracked ids seeded on the first real fetch: every component whose name does not
/// contain "Government" (case-insensitive).
pub fn seed_tracked_ids(_components: &[Component]) -> Vec<String> {
    todo!("wave 1: status")
}

/// 0 operational/unknown, 1 degraded or maintenance, 2 partial, 3 major.
pub fn severity(_component_status: &str) -> u8 {
    todo!("wave 1: status")
}

/// Max severity over tracked components → none | minor | major | critical.
pub fn effective_indicator(_components: &[Component], _tracked: &[String]) -> String {
    todo!("wave 1: status")
}

/// Build the UI view. `components` falls back to `default_components()` when the
/// summary is `None` or has no components.
pub fn build_view(
    _summary: Option<&StatusSummary>,
    _tracked: &[String],
    _last_updated: Option<DateTime<Utc>>,
) -> Option<StatusView> {
    todo!("wave 1: status")
}

/// Status-change toast: only when this is not the first fetch of this run, a
/// previous effective indicator exists, it differs, and status alerts are on.
/// "none" → "Claude is back online" / "All systems operational";
/// otherwise "Claude status: {description}" / "Visit status.claude.com for details".
pub fn transition_toast(
    _is_first_fetch_this_run: bool,
    _previous: Option<&str>,
    _effective: &str,
    _description: &str,
    _alerts_enabled: bool,
) -> Option<Toast> {
    todo!("wave 1: status")
}
