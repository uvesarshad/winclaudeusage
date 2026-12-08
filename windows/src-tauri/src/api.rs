//! claude.ai HTTP client (plan §5). Read-only GETs; never POST.
//!
//! FROZEN CONTRACT (wave 0): `ApiError`, `ClaudeClient` and the public fns below.
//! - Sends the full pasted cookie string and the macOS headers (Accept */*,
//!   Content-Type application/json, Origin/Referer https://claude.ai, a Chrome UA).
//! - 401/403 → `Unauthorized`. A Cloudflare challenge (HTML "Just a moment" page or
//!   `cf-mitigated: challenge` header) → retried once through `webfetch` (R1 fallback).
//! - Never logs the cookie or full response bodies.

use serde_json::Value;
use tauri::AppHandle;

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
    #[allow(dead_code)]
    app: AppHandle,
}

impl ClaudeClient {
    pub fn new(app: AppHandle) -> Self {
        ClaudeClient { app }
    }

    /// Org id from `lastActiveOrg` in the cookie, else `GET /api/bootstrap`.
    pub async fn org_id(&self, _cookie: &str) -> Result<String, ApiError> {
        todo!("wave 1: api")
    }

    /// Org id, then usage + limit resets + overage + prepaid (concurrently).
    /// An org-id failure is reported as `usage: Err(..)`.
    pub async fn fetch_all(&self, _cookie: &str) -> UsageFetch {
        todo!("wave 1: api")
    }
}

/// GET a public JSON document (status summary, update feed). No cookie.
pub async fn get_public_json(_url: &str) -> Result<Value, ApiError> {
    todo!("wave 1: api")
}
