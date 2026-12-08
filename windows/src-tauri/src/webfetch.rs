//! R1 fallback: issue a claude.ai GET from a hidden WebView2 (looks like Edge to
//! Cloudflare) when the plain HTTP client gets a challenge.
//!
//! FROZEN CONTRACT (wave 0): `get_json`.

use serde_json::Value;
use tauri::AppHandle;

use crate::api::ApiError;

/// Label of the hidden window used for fallback requests (never shown).
pub const WEBFETCH_LABEL: &str = "webfetch";

/// GET `url` (a claude.ai API URL) from a hidden WebView2 window carrying `cookie`,
/// and return the parsed JSON body. Status mapping matches `api::ApiError`.
pub async fn get_json(_app: &AppHandle, _url: &str, _cookie: &str) -> Result<Value, ApiError> {
    todo!("wave 1: webfetch")
}
