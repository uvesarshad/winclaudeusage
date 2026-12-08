//! claude.ai HTTP client (plan §5). Read-only GETs; never POST.
//!
//! FROZEN CONTRACT (wave 0): `ApiError`, `ClaudeClient` and the public fns below.
//! - Sends the full pasted cookie string and the macOS headers (Accept */*,
//!   Content-Type application/json, Origin/Referer https://claude.ai, a Chrome UA).
//! - 401/403 → `Unauthorized`. A Cloudflare challenge (HTML "Just a moment" page or
//!   `cf-mitigated: challenge` header) → retried once through `webfetch` (R1 fallback).
//! - Never logs the cookie or full response bodies.
//!
//! # Flow
//! 1. Org id: `lastActiveOrg` from the pasted cookie, else `GET /api/bootstrap`
//!    (sent with the *full* cookie string; the macOS app wrongly prefixed
//!    `sessionKey=` here).
//! 2. The four usage endpoints are requested concurrently over plain HTTP.
//! 3. Responses are classified by [`classify`]. Cloudflare challenge detection runs
//!    *first*: a managed challenge is served with status 403, which must not be
//!    read as an expired cookie.
//! 4. Requests that came back as a challenge are retried through the hidden
//!    WebView2 (`webfetch::get_json`), one at a time and `usage` first. If the
//!    `usage` retry is still challenged, the others are not retried (each retry can
//!    take up to ~30 s and they would all fail the same way).
//!
//! # Logging
//! Only the endpoint kind (`usage`, `overage`, …) and the status or error class are
//! logged. URLs are never logged (they contain the org id); transport error strings
//! are built from `reqwest::Error::without_url` and passed through
//! `logging::redact`.
//!
//! # Debug aid
//! `CUB_FORCE_WEBFETCH=1` sends every claude.ai request straight through the
//! WebView2 path, to check that mechanism at runtime (a dummy cookie must come back
//! as `Unauthorized`, not hang).

use std::sync::OnceLock;
use std::time::Duration;

use log::{debug, info, warn};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::Value;
use tauri::AppHandle;

use crate::logging::redact;
use crate::webfetch;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// 401 or 403 from claude.ai: cookie expired / invalid.
    Unauthorized(u16),
    /// Cloudflare challenge that the WebView2 fallback could not get past either.
    Challenge,
    /// Any other non-2xx status.
    Http(u16),
    /// Transport failure (offline, DNS, timeout, TLS).
    Network(String),
    /// Body was not JSON.
    Parse,
}

/// The four raw responses one usage refresh needs. Only `usage` is required;
/// the others keep their previous value on failure.
#[derive(Debug)]
pub struct UsageFetch {
    pub usage: Result<Value, ApiError>,
    pub limit_resets: Result<Value, ApiError>,
    pub overage: Result<Value, ApiError>,
    pub prepaid: Result<Value, ApiError>,
}

#[derive(Clone)]
pub struct ClaudeClient {
    app: AppHandle,
}

pub(crate) const BASE_URL: &str = "https://claude.ai";
/// The macOS app's User-Agent (Chrome 120 on macOS), kept verbatim.
const CHROME_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
const CLAUDE_TIMEOUT: Duration = Duration::from_secs(20);
const PUBLIC_TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

impl ClaudeClient {
    pub fn new(app: AppHandle) -> Self {
        ClaudeClient { app }
    }

    /// Org id from `lastActiveOrg` in the cookie, else `GET /api/bootstrap`.
    pub async fn org_id(&self, cookie: &str) -> Result<String, ApiError> {
        if let Some(org) = cub_core::parse::org_id_from_cookie(cookie) {
            return Ok(org);
        }
        let url = format!("{BASE_URL}/api/bootstrap");
        let json = self.get_claude("bootstrap", &url, cookie).await?;
        cub_core::parse::parse_bootstrap(&json).ok_or_else(|| {
            info!("claude.ai bootstrap: no lastActiveOrgId in response");
            ApiError::Parse
        })
    }

    /// Org id, then usage + limit resets + overage + prepaid (concurrently).
    /// An org-id failure is reported as `usage: Err(..)`.
    pub async fn fetch_all(&self, cookie: &str) -> UsageFetch {
        let org = match self.org_id(cookie).await {
            Ok(org) => org,
            Err(e) => {
                return UsageFetch {
                    usage: Err(e.clone()),
                    limit_resets: Err(e.clone()),
                    overage: Err(e.clone()),
                    prepaid: Err(e),
                }
            }
        };
        let base = format!("{BASE_URL}/api/organizations/{org}");
        let targets: [(&'static str, String); 4] = [
            ("usage", format!("{base}/usage")),
            (
                "limit_resets",
                format!("{base}/usage?cedar_ember=1&skip_spend=1"),
            ),
            ("overage", format!("{base}/overage_spend_limit")),
            ("prepaid", format!("{base}/prepaid/credits")),
        ];

        let mut results: [Result<Value, ApiError>; 4] = if force_webfetch() {
            std::array::from_fn(|_| Err(ApiError::Challenge))
        } else {
            let (a, b, c, d) = tokio::join!(
                http_get_claude(targets[0].0, &targets[0].1, cookie),
                http_get_claude(targets[1].0, &targets[1].1, cookie),
                http_get_claude(targets[2].0, &targets[2].1, cookie),
                http_get_claude(targets[3].0, &targets[3].1, cookie),
            );
            [a, b, c, d]
        };

        // R1 fallback: retry challenged requests through WebView2, usage first.
        let mut give_up = false;
        for (i, (kind, url)) in targets.iter().enumerate() {
            if results[i] != Err(ApiError::Challenge) || give_up {
                continue;
            }
            let r = self.via_webfetch(kind, url, cookie).await;
            if i == 0 && r == Err(ApiError::Challenge) {
                give_up = true;
            }
            results[i] = r;
        }

        let [usage, limit_resets, overage, prepaid] = results;
        UsageFetch {
            usage,
            limit_resets,
            overage,
            prepaid,
        }
    }

    /// One claude.ai GET: plain HTTP, then the WebView2 fallback on a challenge.
    async fn get_claude(
        &self,
        kind: &'static str,
        url: &str,
        cookie: &str,
    ) -> Result<Value, ApiError> {
        if !force_webfetch() {
            match http_get_claude(kind, url, cookie).await {
                Err(ApiError::Challenge) => {}
                other => return other,
            }
        }
        self.via_webfetch(kind, url, cookie).await
    }

    async fn via_webfetch(
        &self,
        kind: &'static str,
        url: &str,
        cookie: &str,
    ) -> Result<Value, ApiError> {
        info!("claude.ai {kind}: retrying through WebView2");
        let r = webfetch::get_json(&self.app, url, cookie).await;
        match &r {
            Ok(_) => info!("claude.ai {kind} (webview): ok"),
            Err(e) => info!("claude.ai {kind} (webview): {}", describe(e)),
        }
        r
    }
}

/// GET a public JSON document (status summary, update feed). No cookie.
pub async fn get_public_json(url: &str) -> Result<Value, ApiError> {
    let client = client()?;
    let resp = client
        .get(url)
        .timeout(PUBLIC_TIMEOUT)
        .header("Cache-Control", "no-cache")
        .header("Accept", "application/json")
        .header(
            "User-Agent",
            concat!("ClaudeUsageBar-Windows/", env!("CARGO_PKG_VERSION")),
        )
        .send()
        .await
        .map_err(transport_error)?;
    let status = resp.status().as_u16();
    if !(200..300).contains(&status) {
        info!("public json: HTTP {status}");
        return Err(ApiError::Http(status));
    }
    let body = resp.bytes().await.map_err(transport_error)?;
    serde_json::from_slice(&body).map_err(|_| ApiError::Parse)
}

// ---------------------------------------------------------------- internals

fn force_webfetch() -> bool {
    std::env::var("CUB_FORCE_WEBFETCH").is_ok_and(|v| v.trim() == "1")
}

/// The shared HTTP client. `None` only if the TLS backend failed to initialise.
fn client() -> Result<&'static reqwest::Client, ApiError> {
    static CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(CLAUDE_TIMEOUT)
                .build()
                .map_err(|e| warn!("http client init failed: {}", redact(&e.to_string())))
                .ok()
        })
        .as_ref()
        .ok_or_else(|| ApiError::Network("HTTP client unavailable".into()))
}

/// The macOS header set for claude.ai API calls.
fn claude_headers(cookie: &str) -> Result<HeaderMap, ApiError> {
    let mut h = HeaderMap::new();
    let cookie = sanitize_cookie(cookie);
    let cookie_value = HeaderValue::from_bytes(cookie.as_bytes()).map_err(|_| {
        info!("claude.ai: pasted cookie is not a valid header value");
        ApiError::Unauthorized(401)
    })?;
    h.insert(reqwest::header::COOKIE, cookie_value);
    h.insert(reqwest::header::ACCEPT, HeaderValue::from_static("*/*"));
    h.insert(
        reqwest::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(reqwest::header::ORIGIN, HeaderValue::from_static(BASE_URL));
    h.insert(reqwest::header::REFERER, HeaderValue::from_static(BASE_URL));
    h.insert(
        reqwest::header::USER_AGENT,
        HeaderValue::from_static(CHROME_UA),
    );
    h.insert(
        HeaderName::from_static("authority"),
        HeaderValue::from_static("claude.ai"),
    );
    Ok(h)
}

/// Drop line breaks / control characters a paste may carry; they are never part
/// of a cookie and would make the header invalid.
fn sanitize_cookie(cookie: &str) -> String {
    cookie
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// One plain-HTTP claude.ai GET, classified. No fallback here.
async fn http_get_claude(kind: &'static str, url: &str, cookie: &str) -> Result<Value, ApiError> {
    let client = client()?;
    let headers = claude_headers(cookie)?;
    let resp = match client.get(url).headers(headers).send().await {
        Ok(r) => r,
        Err(e) => {
            let err = transport_error(e);
            info!("claude.ai {kind}: {}", describe(&err));
            return Err(err);
        }
    };
    let status = resp.status().as_u16();
    let content_type = header_str(resp.headers(), "content-type");
    let cf_mitigated = header_str(resp.headers(), "cf-mitigated");
    let body = match resp.bytes().await {
        Ok(b) => b,
        Err(e) => {
            let err = transport_error(e);
            info!(
                "claude.ai {kind}: HTTP {status}, body read failed: {}",
                describe(&err)
            );
            return Err(err);
        }
    };
    let result = classify(status, &content_type, &cf_mitigated, &body);
    match &result {
        Ok(_) => debug!("claude.ai {kind}: HTTP {status}"),
        Err(e) => info!("claude.ai {kind}: HTTP {status} → {}", describe(e)),
    }
    result
}

fn header_str(h: &HeaderMap, name: &str) -> String {
    h.get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

/// Transport error → `Network`, without the URL (it contains the org id).
fn transport_error(e: reqwest::Error) -> ApiError {
    let kind = if e.is_timeout() {
        "timeout"
    } else if e.is_connect() {
        "connect failed"
    } else {
        "request failed"
    };
    let e = e.without_url();
    let mut msg = kind.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        source = s.source();
    }
    ApiError::Network(redact(&msg))
}

/// Log-safe one-liner for an error.
pub(crate) fn describe(e: &ApiError) -> String {
    match e {
        ApiError::Unauthorized(c) => format!("unauthorized ({c})"),
        ApiError::Challenge => "Cloudflare challenge".into(),
        ApiError::Http(c) => format!("HTTP {c}"),
        ApiError::Network(m) => format!("network error: {}", redact(m)),
        ApiError::Parse => "invalid JSON".into(),
    }
}

/// Endpoint kind of a claude.ai API URL, for logs (never log the URL itself).
pub(crate) fn kind_of(url: &str) -> &'static str {
    let path = url.split('#').next().unwrap_or(url);
    if path.contains("cedar_ember=") {
        "limit_resets"
    } else if path.contains("/api/bootstrap") {
        "bootstrap"
    } else if path.contains("/overage_spend_limit") {
        "overage"
    } else if path.contains("/prepaid/credits") {
        "prepaid"
    } else if path
        .split('?')
        .next()
        .is_some_and(|p| p.ends_with("/usage"))
    {
        "usage"
    } else {
        "other"
    }
}

/// Is this response a Cloudflare challenge rather than an API answer?
/// `cf-mitigated: challenge`, or an HTML page carrying the challenge markers.
pub(crate) fn is_challenge(content_type: &str, cf_mitigated: &str, body: &[u8]) -> bool {
    if cf_mitigated.trim().eq_ignore_ascii_case("challenge") {
        return true;
    }
    if !content_type.to_ascii_lowercase().contains("text/html") {
        return false;
    }
    let text = String::from_utf8_lossy(body);
    ["Just a moment", "challenge-platform", "_cf_chl_opt"]
        .iter()
        .any(|m| text.contains(m))
}

/// Map one response to the API result. Challenge detection runs first (a managed
/// challenge comes with status 403); then 401/403 → `Unauthorized`, other non-2xx
/// → `Http`, and a 2xx body that isn't JSON → `Parse`.
pub(crate) fn classify(
    status: u16,
    content_type: &str,
    cf_mitigated: &str,
    body: &[u8],
) -> Result<Value, ApiError> {
    if is_challenge(content_type, cf_mitigated, body) {
        return Err(ApiError::Challenge);
    }
    match status {
        401 | 403 => Err(ApiError::Unauthorized(status)),
        200..=299 => serde_json::from_slice(body).map_err(|_| ApiError::Parse),
        _ => Err(ApiError::Http(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHALLENGE_HTML: &str = "<!DOCTYPE html><html><head><title>Just a moment...</title>\
        <script>window._cf_chl_opt={cvId:'3'};</script>\
        <script src=\"/cdn-cgi/challenge-platform/h/g/orchestrate/chl_page/v1\"></script></head></html>";

    #[test]
    fn challenge_by_header_beats_403() {
        assert_eq!(
            classify(
                403,
                "text/html; charset=UTF-8",
                "challenge",
                b"<html></html>"
            ),
            Err(ApiError::Challenge)
        );
        assert_eq!(
            classify(403, "application/json", "Challenge", b"{}"),
            Err(ApiError::Challenge)
        );
    }

    #[test]
    fn challenge_by_html_body() {
        assert_eq!(
            classify(
                403,
                "text/html; charset=UTF-8",
                "",
                CHALLENGE_HTML.as_bytes()
            ),
            Err(ApiError::Challenge)
        );
        assert_eq!(
            classify(
                503,
                "text/html",
                "",
                b"<html>... /cdn-cgi/challenge-platform/ ...</html>"
            ),
            Err(ApiError::Challenge)
        );
        // Even a 200 HTML interstitial is a challenge, not a parse error.
        assert_eq!(
            classify(200, "text/html", "", b"<title>Just a moment...</title>"),
            Err(ApiError::Challenge)
        );
    }

    #[test]
    fn challenge_markers_in_json_are_ignored() {
        let body = br#"{"note":"Just a moment"}"#;
        assert!(!is_challenge("application/json", "", body));
        assert_eq!(
            classify(200, "application/json", "", body),
            Ok(serde_json::json!({"note": "Just a moment"}))
        );
    }

    #[test]
    fn plain_403_and_401_are_unauthorized() {
        let body = br#"{"type":"error","error":{"type":"permission_error"}}"#;
        assert_eq!(
            classify(403, "application/json", "", body),
            Err(ApiError::Unauthorized(403))
        );
        assert_eq!(
            classify(401, "application/json", "", body),
            Err(ApiError::Unauthorized(401))
        );
        // A non-challenge HTML 403 is still treated as unauthorized.
        assert_eq!(
            classify(403, "text/html", "", b"<html>Forbidden</html>"),
            Err(ApiError::Unauthorized(403))
        );
    }

    #[test]
    fn other_statuses_and_parse() {
        assert_eq!(
            classify(404, "application/json", "", b"{}"),
            Err(ApiError::Http(404))
        );
        assert_eq!(classify(429, "", "", b""), Err(ApiError::Http(429)));
        assert_eq!(
            classify(500, "text/html", "", b"<html>oops</html>"),
            Err(ApiError::Http(500))
        );
        assert_eq!(
            classify(200, "application/json", "", b"not json"),
            Err(ApiError::Parse)
        );
        assert_eq!(classify(204, "", "", b""), Err(ApiError::Parse));
        assert_eq!(
            classify(
                200,
                "application/json",
                "",
                br#"{"five_hour":{"utilization":12}}"#
            ),
            Ok(serde_json::json!({"five_hour": {"utilization": 12}}))
        );
    }

    #[test]
    fn kinds_never_need_the_url() {
        let b = "https://claude.ai/api/organizations/abc-123";
        assert_eq!(kind_of(&format!("{b}/usage")), "usage");
        assert_eq!(
            kind_of(&format!("{b}/usage?cedar_ember=1&skip_spend=1")),
            "limit_resets"
        );
        assert_eq!(kind_of(&format!("{b}/overage_spend_limit")), "overage");
        assert_eq!(kind_of(&format!("{b}/prepaid/credits")), "prepaid");
        assert_eq!(kind_of("https://claude.ai/api/bootstrap"), "bootstrap");
        assert_eq!(kind_of("https://claude.ai/api/other"), "other");
    }

    #[test]
    fn headers_match_macos() {
        let h = claude_headers("sessionKey=sk-ant-x; lastActiveOrg=org\r\n").unwrap();
        assert_eq!(h["cookie"], "sessionKey=sk-ant-x; lastActiveOrg=org");
        assert_eq!(h["accept"], "*/*");
        assert_eq!(h["content-type"], "application/json");
        assert_eq!(h["origin"], "https://claude.ai");
        assert_eq!(h["referer"], "https://claude.ai");
        assert_eq!(h["authority"], "claude.ai");
        assert!(h["user-agent"]
            .to_str()
            .unwrap()
            .contains("Chrome/120.0.0.0"));
    }

    #[test]
    fn describe_is_short_and_log_safe() {
        assert_eq!(describe(&ApiError::Unauthorized(403)), "unauthorized (403)");
        assert_eq!(describe(&ApiError::Challenge), "Cloudflare challenge");
        assert_eq!(describe(&ApiError::Http(502)), "HTTP 502");
        assert_eq!(describe(&ApiError::Parse), "invalid JSON");
    }
}
