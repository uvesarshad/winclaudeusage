//! Pure JSON → model parsers for the claude.ai endpoints.
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//! Tolerant by design (plan R2): a missing or oddly-typed field hides that row;
//! it never fails the whole parse. Behaviour source of truth: `UsageManager`
//! in app/ClaudeUsageBar.swift.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::model::{OverageData, PrepaidCredits, ResetGrant, UsageData};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The body is not a JSON object.
    NotAnObject,
}

/// Parse an ISO-8601 timestamp with or without fractional seconds.
pub fn parse_date(_s: &str) -> Option<DateTime<Utc>> {
    todo!("wave 1: parse")
}

/// `lastActiveOrg=<id>` from the pasted cookie string (parts split on ';', trimmed).
pub fn org_id_from_cookie(_cookie: &str) -> Option<String> {
    todo!("wave 1: parse")
}

/// `account.lastActiveOrgId` from /api/bootstrap.
pub fn parse_bootstrap(_json: &Value) -> Option<String> {
    todo!("wave 1: parse")
}

/// /usage → `five_hour`, `seven_day`, `seven_day_sonnet`, `limits[]` (Fable), `iguana_necktie`.
/// Utilization numbers may be ints or floats; truncate toward zero.
pub fn parse_usage(_json: &Value) -> Result<UsageData, ParseError> {
    todo!("wave 1: parse")
}

/// /overage_spend_limit → spend, limit, currency (default "USD"), `disabled_until`.
pub fn parse_overage(_json: &Value) -> OverageData {
    todo!("wave 1: parse")
}

/// /prepaid/credits → `amount`, else sum of `remaining_amount_minor_units` over
/// `tranches` and `promo_tranches`; plus `currency`.
pub fn parse_prepaid(_json: &Value) -> PrepaidCredits {
    todo!("wave 1: parse")
}

/// The `cedar_ember` object from /usage?cedar_ember=1 → usable grants
/// (eligible, resets_left > 0, not paused, now < ends_at, starts_at <= now).
pub fn parse_limit_resets(_cedar_ember: Option<&Value>, _now: DateTime<Utc>) -> Vec<ResetGrant> {
    todo!("wave 1: parse")
}
