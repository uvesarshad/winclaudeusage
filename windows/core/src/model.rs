//! Usage data model: what the claude.ai endpoints tell us, after parsing.
//!
//! FROZEN CONTRACT (wave 0). Field names serialize to camelCase and are mirrored
//! by hand in `windows/src/lib/types.ts`; change both together.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// One percentage limit (session, weekly, weekly Sonnet, weekly Fable).
///
/// `utilization` is a whole percent, truncated toward zero exactly like the
/// macOS app's `Int(double)`; it can exceed 100.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limit {
    pub utilization: i64,
    pub resets_at: Option<DateTime<Utc>>,
}

/// Dollar allowance claude.ai calls `iguana_necktie` ("Claude session credits").
/// Only present when `limit_dollars > 0`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionCredits {
    pub used: f64,
    pub limit: f64,
    pub resets_at: Option<DateTime<Utc>>,
}

/// Parsed `GET /api/organizations/{org}/usage`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageData {
    /// `None` when the response has no `five_hour` object (plan has no 5-hour
    /// limit). `Some` even at 0% — the UI hides the row at <1%, but the tray
    /// still follows the session whenever it exists (macOS `hasSession`).
    pub session: Option<Limit>,
    /// Always present after a successful fetch; 0% when missing in the payload.
    pub weekly: Limit,
    /// `seven_day_sonnet`, when the object is present.
    pub weekly_sonnet: Option<Limit>,
    /// The `limits[]` entry whose `scope.model.display_name == "Fable"`.
    pub weekly_fable: Option<Limit>,
    pub session_credits: Option<SessionCredits>,
}

/// Parsed `GET …/overage_spend_limit` (extra usage). Amounts in minor units.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverageData {
    pub spent_minor: i64,
    pub limit_minor: i64,
    /// Defaults to "USD" when missing (macOS behaviour).
    pub currency: String,
    /// `disabled_until`.
    pub resets_at: Option<DateTime<Utc>>,
}

/// Parsed `GET …/prepaid/credits` (free/promo credits balance).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepaidCredits {
    pub amount_minor: i64,
    pub currency: Option<String>,
}

/// A banked usage-limit reset the user can trigger on claude.ai (`cedar_ember`).
/// Read-only: the app never POSTs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetGrant {
    pub title: String,
    pub count: i64,
    pub expires_at: Option<DateTime<Utc>>,
}

/// Everything the usage panel renders, merged from the four endpoints.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSnapshot {
    pub usage: UsageData,
    /// Last good overage response (kept when a later fetch of it fails).
    pub extra: Option<OverageData>,
    pub free_credits_minor: i64,
    /// Currency for extra usage and free credits ("USD" default).
    pub credit_currency: String,
    pub limit_resets: Vec<ResetGrant>,
    /// When the `/usage` response was last parsed successfully.
    pub fetched_at: Option<DateTime<Utc>>,
}

impl UsageSnapshot {
    /// The extra-usage "has credit usage" flag: spend > 0.
    pub fn has_credit_usage(&self) -> bool {
        self.extra
            .as_ref()
            .map(|e| e.spent_minor > 0)
            .unwrap_or(false)
    }

    /// Total banked resets available.
    pub fn limit_resets_left(&self) -> i64 {
        self.limit_resets.iter().map(|g| g.count).sum()
    }
}

/// Which limit the tray icon and the usage alerts follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HeadlineKind {
    Session,
    Weekly,
}

/// The headline number: session when the plan has one, else weekly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Headline {
    pub percent: i64,
    pub kind: HeadlineKind,
}

impl UsageData {
    /// macOS `updateStatusBar`: session if `hasSession`, else weekly.
    pub fn headline(&self) -> Headline {
        match &self.session {
            Some(s) => Headline {
                percent: s.utilization,
                kind: HeadlineKind::Session,
            },
            None => Headline {
                percent: self.weekly.utilization,
                kind: HeadlineKind::Weekly,
            },
        }
    }
}

/// Colour band used by bars and the tray icon: <70 green, <90 orange, else red.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Green,
    Orange,
    Red,
}

impl Band {
    /// `percent` is a whole percent (0–100+).
    pub fn for_percent(percent: i64) -> Band {
        if percent < 70 {
            Band::Green
        } else if percent < 90 {
            Band::Orange
        } else {
            Band::Red
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_edges() {
        assert_eq!(Band::for_percent(0), Band::Green);
        assert_eq!(Band::for_percent(69), Band::Green);
        assert_eq!(Band::for_percent(70), Band::Orange);
        assert_eq!(Band::for_percent(89), Band::Orange);
        assert_eq!(Band::for_percent(90), Band::Red);
        assert_eq!(Band::for_percent(140), Band::Red);
    }

    #[test]
    fn headline_follows_weekly_without_session() {
        let mut u = UsageData::default();
        u.weekly.utilization = 42;
        assert_eq!(
            u.headline(),
            Headline {
                percent: 42,
                kind: HeadlineKind::Weekly
            }
        );
        u.session = Some(Limit {
            utilization: 0,
            resets_at: None,
        });
        assert_eq!(
            u.headline(),
            Headline {
                percent: 0,
                kind: HeadlineKind::Session
            }
        );
    }
}
