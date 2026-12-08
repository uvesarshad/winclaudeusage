//! Rolling log file in %LOCALAPPDATA%\<identifier>\logs (tauri-plugin-log).
//! Never log the cookie or full response bodies; use `redact` on anything that
//! might contain one.
//!
//! The file is `claudeusagebar.log`. When it passes ~1 MB the plugin renames it
//! with a timestamp and starts a new one, keeping the [`KEEP_FILES`] most recent
//! rotated files. Timestamps (lines and rotated names) use local time. Level is
//! Info; chatty dependency crates are held at Warn. Stdout logging is added in
//! debug builds only.
//!
//! `redact` is best-effort masking, not a parser: it masks
//! - the value of any `name=value` pair whose value is longer than 12 chars
//!   (value ends at whitespace or one of `;&,"'()[]{}<>`), giving `name=***`;
//! - any `sk-ant-...` token, giving `sk-ant-***`.
//!
//! Over-masking (e.g. long query-string values) is accepted.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use log::LevelFilter;
use tauri::plugin::TauriPlugin;
use tauri::Wry;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

const LOG_FILE_NAME: &str = "claudeusagebar";
const MAX_FILE_BYTES: u128 = 1_000_000;
/// Rotated files kept alongside the live log.
const KEEP_FILES: usize = 3;
/// Dependencies that are noisy at Info.
const QUIET_CRATES: &[&str] = &[
    "reqwest",
    "hyper",
    "hyper_util",
    "tao",
    "wry",
    "tracing",
    "keyring",
];

/// The configured log plugin (file target with rotation, plus stdout in debug).
pub fn plugin() -> TauriPlugin<Wry> {
    let mut targets = vec![Target::new(TargetKind::LogDir {
        file_name: Some(LOG_FILE_NAME.to_string()),
    })];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stdout));
    }
    let mut builder = tauri_plugin_log::Builder::new()
        .clear_targets()
        .targets(targets)
        .level(LevelFilter::Info)
        .max_file_size(MAX_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEEP_FILES))
        .timezone_strategy(TimezoneStrategy::UseLocal);
    for name in QUIET_CRATES {
        builder = builder.level_for(*name, LevelFilter::Warn);
    }
    builder.build()
}

/// Mask anything that looks like a cookie/session value in `s`.
pub fn redact(s: &str) -> String {
    mask_sk_ant(&mask_pairs(s))
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

fn is_value_end(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            ';' | '&' | ',' | '"' | '\'' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>'
        )
}

/// `name=<value longer than 12 chars>` becomes `name=***`.
fn mask_pairs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(eq) = rest.find('=') {
        let before = &rest[..eq];
        let after = &rest[eq + 1..];
        out.push_str(before);
        out.push('=');
        let has_name = before.chars().next_back().is_some_and(is_name_char);
        let end = after.find(is_value_end).unwrap_or(after.len());
        if has_name && after[..end].chars().count() > 12 {
            out.push_str("***");
            rest = &after[end..];
        } else {
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `sk-ant-<token>` becomes `sk-ant-***` (an existing `***` is absorbed, so it is idempotent).
fn mask_sk_ant(s: &str) -> String {
    const PREFIX: &str = "sk-ant-";
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(PREFIX) {
        out.push_str(&rest[..i]);
        out.push_str("sk-ant-***");
        let tail = &rest[i + PREFIX.len()..];
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '*')))
            .unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_long_cookie_values() {
        let s = "Cookie: sessionKey=sk-ant-sid01-AbCdEfGhIjKlMnOp; lastActiveOrg=0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0; theme=dark";
        let r = redact(s);
        assert_eq!(r, "Cookie: sessionKey=***; lastActiveOrg=***; theme=dark");
    }

    #[test]
    fn keeps_short_values() {
        assert_eq!(
            redact("status=200 retry=3 mode=countdown"),
            "status=200 retry=3 mode=countdown"
        );
        // Exactly 12 chars is kept, 13 is masked.
        assert_eq!(redact("a=123456789012"), "a=123456789012");
        assert_eq!(redact("a=1234567890123"), "a=***");
    }

    #[test]
    fn masks_bare_sk_ant_tokens() {
        assert_eq!(
            redact("Authorization: Bearer sk-ant-api03-xyzXYZ_0123-abc, next"),
            "Authorization: Bearer sk-ant-***, next"
        );
        assert_eq!(redact("got sk-ant-"), "got sk-ant-***");
        assert_eq!(
            redact("two sk-ant-aaa sk-ant-bbb."),
            "two sk-ant-*** sk-ant-***."
        );
    }

    #[test]
    fn handles_query_strings_padding_and_odd_input() {
        assert_eq!(
            redact("GET /api?org=abcdefghijklmnopq&x=1"),
            "GET /api?org=***&x=1"
        );
        assert_eq!(redact("token=QUJDREVGR0hJSktMTU5PUA=="), "token=***");
        assert_eq!(redact("a == b"), "a == b");
        assert_eq!(
            redact("=abcdefghijklmnopqrstuvwxyz"),
            "=abcdefghijklmnopqrstuvwxyz"
        );
        assert_eq!(redact(""), "");
        assert_eq!(
            redact("naïve=日本語の長いクッキーの値ですよね本当に"),
            "naïve=***"
        );
    }

    #[test]
    fn redact_is_idempotent() {
        let once = redact("sessionKey=sk-ant-sid01-0123456789abcdef; k=sk-ant-x");
        assert_eq!(redact(&once), once);
        assert!(!once.contains("0123456789abcdef"));
    }
}
