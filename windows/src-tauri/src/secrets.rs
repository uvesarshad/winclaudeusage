//! Session cookie in Windows Credential Manager (encrypted per user).
//! One credential set per account id. Cookie strings can exceed the 2560-byte
//! generic-credential blob limit, so long values are split across numbered parts.
//! Never logs the cookie.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

/// Credential target prefix: "ClaudeUsageBar/<account_id>[/partN]".
pub const SERVICE: &str = "ClaudeUsageBar";

pub fn save_cookie(_account_id: &str, _cookie: &str) -> Result<(), String> {
    todo!("wave 1: secrets")
}

pub fn load_cookie(_account_id: &str) -> Option<String> {
    todo!("wave 1: secrets")
}

pub fn clear_cookie(_account_id: &str) -> Result<(), String> {
    todo!("wave 1: secrets")
}
