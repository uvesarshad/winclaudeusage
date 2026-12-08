//! Pure JSON → model parsers for the claude.ai endpoints.
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//! Tolerant by design (plan R2): a missing or oddly-typed field hides that row;
//! it never fails the whole parse. Behaviour source of truth: `UsageManager`
//! in app/ClaudeUsageBar.swift.
//!
//! Shared rules for every parser here:
//! - Numbers may arrive as JSON ints or floats. Whole-number fields are
//!   truncated toward zero (`Int(double)` on macOS); huge values saturate.
//!   Booleans and numeric-looking strings are *not* numbers and count as missing.
//! - Timestamps go through [`parse_date`], which is more lenient than macOS
//!   (see there).
//! - Array entries that are not objects are skipped individually. (macOS cast
//!   the whole array with `as? [[String: Any]]`, so one bad entry dropped the
//!   entire list; skipping just the bad entry is a deliberate improvement.)

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

use crate::model::{Limit, OverageData, PrepaidCredits, ResetGrant, SessionCredits, UsageData};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The body is not a JSON object.
    NotAnObject,
}

/// Title used for a reset grant without a usable `label`.
const DEFAULT_RESET_TITLE: &str = "Usage-limit reset";

/// Parse an ISO-8601 timestamp with or without fractional seconds.
///
/// Accepts RFC 3339 / ISO-8601 internet date-times with `Z` or a numeric offset
/// (`+02:00`), with or without fractional seconds, and normalises to UTC.
/// Surrounding whitespace is ignored. A timestamp without any zone is rejected
/// (as on macOS: `.withInternetDateTime` requires one).
///
/// Deliberate improvement over macOS: the usage-limit `resets_at` fields on
/// macOS only accepted fractional seconds (`.withFractionalSeconds`), so a
/// payload like `2026-01-01T00:00:00Z` silently lost its reset time there.
/// Here every date field accepts both forms.
pub fn parse_date(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s.trim())
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

/// `lastActiveOrg=<id>` from the pasted cookie string (parts split on ';', trimmed).
///
/// Returns `None` when the part is missing *or its value is empty*, so the
/// caller falls back to `/api/bootstrap` (macOS would have used an empty id and
/// failed the fetch). The first `lastActiveOrg=` part wins, as on macOS.
pub fn org_id_from_cookie(cookie: &str) -> Option<String> {
    cookie
        .split(';')
        .map(str::trim)
        .find_map(|part| part.strip_prefix("lastActiveOrg="))
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// `account.lastActiveOrgId` from /api/bootstrap.
///
/// `None` when the path is missing, not a string, or an empty string.
pub fn parse_bootstrap(json: &Value) -> Option<String> {
    json.get("account")?
        .get("lastActiveOrgId")?
        .as_str()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

/// /usage → `five_hour`, `seven_day`, `seven_day_sonnet`, `limits[]` (Fable), `iguana_necktie`.
/// Utilization numbers may be ints or floats; truncate toward zero.
///
/// Row rules:
/// - `session`: `Some` whenever `five_hour` is an object (utilization 0 when
///   missing); `None` when absent, `null` or any non-object.
/// - `weekly`: from `seven_day`; defaults to 0% with no reset when missing.
/// - `weekly_sonnet`: `Some` whenever `seven_day_sonnet` is an object.
/// - `weekly_fable`: the first `limits[]` entry whose
///   `scope.model.display_name == "Fable"`, read from `percent` / `resets_at`.
/// - `session_credits`: `iguana_necktie` only when `limit_dollars > 0`
///   (`used_dollars` defaults to 0).
///
/// Only a non-object body is an error.
pub fn parse_usage(json: &Value) -> Result<UsageData, ParseError> {
    let obj = json.as_object().ok_or(ParseError::NotAnObject)?;

    let session = obj
        .get("five_hour")
        .and_then(Value::as_object)
        .map(|o| limit_from(o, "utilization"));

    let weekly = obj
        .get("seven_day")
        .and_then(Value::as_object)
        .map(|o| limit_from(o, "utilization"))
        .unwrap_or_default();

    let weekly_sonnet = obj
        .get("seven_day_sonnet")
        .and_then(Value::as_object)
        .map(|o| limit_from(o, "utilization"));

    let weekly_fable = obj
        .get("limits")
        .and_then(Value::as_array)
        .and_then(|limits| {
            limits
                .iter()
                .filter_map(Value::as_object)
                .find(|entry| is_fable(entry))
        })
        .map(|o| limit_from(o, "percent"));

    let session_credits = obj
        .get("iguana_necktie")
        .and_then(Value::as_object)
        .and_then(|c| {
            let limit = num_f64(c.get("limit_dollars"))?;
            (limit > 0.0).then(|| SessionCredits {
                used: num_f64(c.get("used_dollars")).unwrap_or(0.0),
                limit,
                resets_at: date_field(c.get("resets_at")),
            })
        });

    Ok(UsageData {
        session,
        weekly,
        weekly_sonnet,
        weekly_fable,
        session_credits,
    })
}

/// /overage_spend_limit → spend, limit, currency (default "USD"), `disabled_until`.
///
/// `used_credits` and `monthly_credit_limit` default to 0; `currency` defaults
/// to "USD" when missing, non-string or empty. A non-object body yields the
/// all-defaults value (0 / 0 / "USD" / no reset).
pub fn parse_overage(json: &Value) -> OverageData {
    OverageData {
        spent_minor: num_i64(json.get("used_credits")).unwrap_or(0),
        limit_minor: num_i64(json.get("monthly_credit_limit")).unwrap_or(0),
        currency: json
            .get("currency")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .unwrap_or("USD")
            .to_owned(),
        resets_at: date_field(json.get("disabled_until")),
    }
}

/// /prepaid/credits → `amount`, else sum of `remaining_amount_minor_units` over
/// `tranches` and `promo_tranches`; plus `currency`.
///
/// `amount` wins whenever it is numeric (even 0). Otherwise each tranche
/// contributes its `remaining_amount_minor_units` (missing/odd → 0). `currency`
/// is `None` unless it is a non-empty string, so the caller keeps its current one.
pub fn parse_prepaid(json: &Value) -> PrepaidCredits {
    let amount_minor = num_i64(json.get("amount")).unwrap_or_else(|| {
        ["tranches", "promo_tranches"]
            .iter()
            .filter_map(|key| json.get(*key).and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_object)
            .map(|t| num_i64(t.get("remaining_amount_minor_units")).unwrap_or(0))
            .fold(0i64, i64::saturating_add)
    });
    PrepaidCredits {
        amount_minor,
        currency: json
            .get("currency")
            .and_then(Value::as_str)
            .filter(|c| !c.is_empty())
            .map(str::to_owned),
    }
}

/// The `cedar_ember` object from /usage?cedar_ember=1 → usable grants
/// (eligible, resets_left > 0, not paused, now < ends_at, starts_at <= now).
///
/// - Nothing unless `eligible` is the JSON boolean `true` and `grants` is an array.
/// - A grant is kept only if `resets_left > 0`, `paused` is not `true`,
///   `ends_at` parses and lies strictly after `now`, and `starts_at` (when it
///   parses) is not after `now`. An unparseable `starts_at` is ignored.
/// - `title` is `label`, or "Usage-limit reset" when missing/non-string/empty;
///   `count` is `resets_left`; `expires_at` is `ends_at`.
pub fn parse_limit_resets(cedar_ember: Option<&Value>, now: DateTime<Utc>) -> Vec<ResetGrant> {
    let Some(obj) = cedar_ember.and_then(Value::as_object) else {
        return Vec::new();
    };
    if obj.get("eligible").and_then(Value::as_bool) != Some(true) {
        return Vec::new();
    }
    let Some(grants) = obj.get("grants").and_then(Value::as_array) else {
        return Vec::new();
    };

    grants
        .iter()
        .filter_map(Value::as_object)
        .filter_map(|g| {
            let left = num_i64(g.get("resets_left")).unwrap_or(0);
            if left <= 0 || g.get("paused").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            let end = date_field(g.get("ends_at")).filter(|end| *end > now)?;
            if date_field(g.get("starts_at")).is_some_and(|start| start > now) {
                return None;
            }
            let title = g
                .get("label")
                .and_then(Value::as_str)
                .filter(|l| !l.trim().is_empty())
                .unwrap_or(DEFAULT_RESET_TITLE)
                .to_owned();
            Some(ResetGrant {
                title,
                count: left,
                expires_at: Some(end),
            })
        })
        .collect()
}

// ------------------------------------------------------------------ helpers

/// A percentage limit from `obj[pct_key]` and `obj["resets_at"]`.
fn limit_from(obj: &Map<String, Value>, pct_key: &str) -> Limit {
    Limit {
        utilization: num_i64(obj.get(pct_key)).unwrap_or(0),
        resets_at: date_field(obj.get("resets_at")),
    }
}

/// `entry.scope.model.display_name == "Fable"`.
fn is_fable(entry: &Map<String, Value>) -> bool {
    entry
        .get("scope")
        .and_then(|s| s.get("model"))
        .and_then(|m| m.get("display_name"))
        .and_then(Value::as_str)
        == Some("Fable")
}

/// A JSON number as `i64`, truncating floats toward zero and saturating at the
/// `i64` range. Non-numbers (including booleans and strings) → `None`.
fn num_i64(v: Option<&Value>) -> Option<i64> {
    let n = v?.as_number()?;
    if let Some(i) = n.as_i64() {
        Some(i)
    } else if n.as_u64().is_some() {
        Some(i64::MAX)
    } else {
        // `as` truncates toward zero and saturates; NaN cannot occur in JSON.
        n.as_f64().map(|f| f as i64)
    }
}

/// A JSON number as `f64`. Non-numbers → `None`.
fn num_f64(v: Option<&Value>) -> Option<f64> {
    v?.as_f64().filter(|f| f.is_finite())
}

/// A string field parsed with [`parse_date`]; anything else → `None`.
fn date_field(v: Option<&Value>) -> Option<DateTime<Utc>> {
    v?.as_str().and_then(parse_date)
}
