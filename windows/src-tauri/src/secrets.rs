//! Session cookie in Windows Credential Manager (encrypted per user).
//! One credential set per account id. Cookie strings can exceed the 2560-byte
//! generic-credential blob limit, so long values are split across numbered parts.
//! Never logs the cookie.
//!
//! Layout (all Generic credentials, user = account id):
//! - `ClaudeUsageBar/<id>` holds only a header, `v1:<n>`, where `n` is the
//!   number of parts.
//! - `ClaudeUsageBar/<id>/part1` .. `part<n>` hold consecutive slices of the
//!   cookie.
//!
//! keyring 3 stores passwords as UTF-16LE, so the 2560-byte limit is 1280 UTF-16
//! code units. Parts are cut on `char` boundaries at no more than
//! [`PART_UNITS`] code units (2000 bytes), leaving headroom and never splitting
//! a surrogate pair.
//!
//! Saving clears the old header and every old part first, then writes the
//! parts, then the header last: a reader never sees a header pointing at parts
//! that were not written. If a write fails midway everything is cleared again
//! (the account then reads as "no cookie", never as a mangled one).
//! Loading treats a missing header, a missing part, or an unknown header as
//! "no cookie" (`None`). Clearing deletes the header and parts `1..` until the
//! first missing part past the header's count; missing entries are not errors.
//! An empty cookie is treated as a clear.
//!
//! All Credential Manager access in this process is serialised by one mutex:
//! concurrent CredWrite/CredDelete calls from several threads of the same
//! process were observed to drop operations (deleted parts reappearing or
//! surviving a clear), which would leave stale cookie fragments behind.

use std::sync::{Mutex, MutexGuard};

use keyring::Entry;

/// Credential target prefix: "ClaudeUsageBar/<account_id>[/partN]".
pub const SERVICE: &str = "ClaudeUsageBar";

/// Max UTF-16 code units per part (2000 bytes; the blob limit is 2560).
const PART_UNITS: usize = 1000;
/// Hard cap on parts (~64 KB of cookie), also bounds probing when clearing.
const MAX_PARTS: usize = 64;
const HEADER_PREFIX: &str = "v1:";

static CRED_LOCK: Mutex<()> = Mutex::new(());

/// Serialise Credential Manager access (see module docs). Poisoning is
/// ignored: the guarded data is `()`, so there is no state to corrupt.
fn cred_lock() -> MutexGuard<'static, ()> {
    CRED_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn save_cookie(account_id: &str, cookie: &str) -> Result<(), String> {
    let _guard = cred_lock();
    if cookie.is_empty() {
        return clear_locked(account_id);
    }
    let parts = split_parts(cookie, PART_UNITS);
    if parts.len() > MAX_PARTS {
        return Err("cookie is too long to store".to_string());
    }
    clear_locked(account_id)?;

    let write_all = || -> Result<(), String> {
        for (i, part) in parts.iter().enumerate() {
            part_entry(account_id, i + 1)?
                .set_password(part)
                .map_err(|e| describe("save cookie part", &e))?;
        }
        header_entry(account_id)?
            .set_password(&format!("{HEADER_PREFIX}{}", parts.len()))
            .map_err(|e| describe("save cookie", &e))
    };
    match write_all() {
        Ok(()) => {
            log::info!("secrets: cookie saved ({} parts)", parts.len());
            Ok(())
        }
        Err(e) => {
            let _ = clear_locked(account_id);
            log::warn!("secrets: {e}");
            Err(e)
        }
    }
}

pub fn load_cookie(account_id: &str) -> Option<String> {
    let _guard = cred_lock();
    let header = match header_entry(account_id).ok()?.get_password() {
        Ok(h) => h,
        Err(keyring::Error::NoEntry) => return None,
        Err(e) => {
            log::warn!("secrets: {}", describe("read cookie", &e));
            return None;
        }
    };
    let Some(count) = parse_header(&header) else {
        log::warn!("secrets: unrecognised cookie header; treating as no cookie");
        return None;
    };
    let mut cookie = String::new();
    for n in 1..=count {
        match part_entry(account_id, n).ok()?.get_password() {
            Ok(p) => cookie.push_str(&p),
            Err(keyring::Error::NoEntry) => {
                log::warn!("secrets: cookie part {n} of {count} missing; treating as no cookie");
                return None;
            }
            Err(e) => {
                log::warn!("secrets: {}", describe("read cookie part", &e));
                return None;
            }
        }
    }
    (!cookie.is_empty()).then_some(cookie)
}

pub fn clear_cookie(account_id: &str) -> Result<(), String> {
    let _guard = cred_lock();
    clear_locked(account_id)
}

/// `clear_cookie` body; caller holds `cred_lock()`.
fn clear_locked(account_id: &str) -> Result<(), String> {
    let header = header_entry(account_id)?;
    let count = match header.get_password() {
        Ok(h) => parse_header(&h).unwrap_or(0),
        Err(_) => 0,
    };
    let mut first_error: Option<String> = None;

    // Delete the header first so a concurrent reader sees "no cookie" rather
    // than a header with parts disappearing underneath it.
    match header.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => {}
        Err(e) => first_error = Some(describe("clear cookie", &e)),
    }
    for n in 1..=MAX_PARTS {
        match part_entry(account_id, n)?.delete_credential() {
            Ok(()) => {}
            Err(keyring::Error::NoEntry) if n > count => break,
            Err(keyring::Error::NoEntry) => {}
            Err(e) => {
                first_error.get_or_insert_with(|| describe("clear cookie part", &e));
            }
        }
    }
    match first_error {
        None => Ok(()),
        Some(e) => {
            log::warn!("secrets: {e}");
            Err(e)
        }
    }
}

fn header_entry(account_id: &str) -> Result<Entry, String> {
    Entry::new_with_target(&format!("{SERVICE}/{account_id}"), SERVICE, account_id)
        .map_err(|e| describe("open credential", &e))
}

fn part_entry(account_id: &str, n: usize) -> Result<Entry, String> {
    let user = format!("{account_id}/part{n}");
    Entry::new_with_target(&format!("{SERVICE}/{user}"), SERVICE, &user)
        .map_err(|e| describe("open credential", &e))
}

fn parse_header(h: &str) -> Option<usize> {
    let n: usize = h.strip_prefix(HEADER_PREFIX)?.parse().ok()?;
    (1..=MAX_PARTS).contains(&n).then_some(n)
}

/// Split `s` into chunks of at most `max_units` UTF-16 code units, on `char`
/// boundaries.
fn split_parts(s: &str, max_units: usize) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut units = 0;
    for (i, c) in s.char_indices() {
        let w = c.len_utf16();
        if units + w > max_units {
            parts.push(&s[start..i]);
            start = i;
            units = 0;
        }
        units += w;
    }
    if start < s.len() {
        parts.push(&s[start..]);
    }
    parts
}

/// Error text that never includes credential contents (`BadEncoding` carries
/// the raw blob, so it is not formatted with `Display`).
fn describe(action: &str, e: &keyring::Error) -> String {
    let detail = match e {
        keyring::Error::NoEntry => "not found".to_string(),
        keyring::Error::BadEncoding(_) => "stored value is not valid text".to_string(),
        keyring::Error::PlatformFailure(inner) | keyring::Error::NoStorageAccess(inner) => {
            inner.to_string()
        }
        keyring::Error::TooLong(attr, max) => format!("{attr} longer than {max}"),
        keyring::Error::Invalid(attr, why) => format!("invalid {attr}: {why}"),
        _ => "credential manager error".to_string(),
    };
    format!("{action}: {detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unique dummy account; cleared on drop even if the test panics.
    struct TestAccount(String);

    impl TestAccount {
        fn new() -> Self {
            TestAccount(format!("test-{}", uuid::Uuid::new_v4()))
        }
    }

    impl Drop for TestAccount {
        fn drop(&mut self) {
            let _ = clear_cookie(&self.0);
        }
    }

    fn synthetic_cookie(len: usize) -> String {
        let mut s = String::from("sessionKey=sk-ant-sid01-");
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut i = 0usize;
        while s.len() < len {
            if i % 97 == 96 {
                s.push_str("; ");
            }
            s.push(alphabet[(i * 7 + 3) % alphabet.len()] as char);
            i += 1;
        }
        s
    }

    fn part_exists(id: &str, n: usize) -> bool {
        let _guard = cred_lock();
        part_entry(id, n).unwrap().get_password().is_ok()
    }

    #[test]
    fn split_respects_limit_and_char_boundaries() {
        let s = "a".repeat(2500);
        let parts = split_parts(&s, PART_UNITS);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.encode_utf16().count() <= PART_UNITS));
        assert_eq!(parts.concat(), s);

        // Surrogate pairs (2 units each) are never split.
        let emoji = "\u{1F600}".repeat(5);
        let parts = split_parts(&emoji, 3);
        assert!(parts.iter().all(|p| p.encode_utf16().count() <= 3));
        assert_eq!(parts.concat(), emoji);

        assert!(split_parts("", PART_UNITS).is_empty());
        assert_eq!(split_parts("abc", PART_UNITS), vec!["abc"]);
    }

    #[test]
    fn header_parsing() {
        assert_eq!(parse_header("v1:3"), Some(3));
        assert_eq!(parse_header("v1:0"), None);
        assert_eq!(parse_header("v1:999"), None);
        assert_eq!(parse_header("sessionKey=abc"), None);
    }

    #[test]
    fn round_trip_overwrite_and_clear() {
        let acct = TestAccount::new();
        let id = acct.0.as_str();

        let long = synthetic_cookie(6 * 1024);
        save_cookie(id, &long).unwrap();
        assert_eq!(load_cookie(id).as_deref(), Some(long.as_str()));
        let long_parts = split_parts(&long, PART_UNITS).len();
        assert!(long_parts >= 6);
        assert!(part_exists(id, long_parts));

        // A shorter cookie leaves no stale parts behind.
        let short = synthetic_cookie(300);
        save_cookie(id, &short).unwrap();
        assert_eq!(load_cookie(id).as_deref(), Some(short.as_str()));
        assert!(part_exists(id, 1));
        for n in 2..=long_parts {
            assert!(!part_exists(id, n), "stale part {n} left behind");
        }

        clear_cookie(id).unwrap();
        assert_eq!(load_cookie(id), None);
        assert!(!part_exists(id, 1));
        // Clearing again is not an error.
        clear_cookie(id).unwrap();
    }

    /// Regression: unserialised concurrent writes/deletes used to leave stale parts.
    #[test]
    fn concurrent_save_and_clear_leave_nothing_behind() {
        let accounts: Vec<TestAccount> = (0..6).map(|_| TestAccount::new()).collect();
        let cookie = synthetic_cookie(5000);
        std::thread::scope(|s| {
            for acct in &accounts {
                let cookie = cookie.as_str();
                s.spawn(move || {
                    save_cookie(&acct.0, cookie).unwrap();
                    assert_eq!(load_cookie(&acct.0).as_deref(), Some(cookie));
                    clear_cookie(&acct.0).unwrap();
                });
            }
        });
        for acct in &accounts {
            assert_eq!(load_cookie(&acct.0), None);
            for n in 1..=split_parts(&cookie, PART_UNITS).len() + 1 {
                assert!(!part_exists(&acct.0, n), "stale part {n} for {}", acct.0);
            }
        }
    }

    #[test]
    fn missing_account_loads_none_and_clears_ok() {
        let acct = TestAccount::new();
        assert_eq!(load_cookie(&acct.0), None);
        clear_cookie(&acct.0).unwrap();
    }

    #[test]
    fn empty_cookie_clears() {
        let acct = TestAccount::new();
        save_cookie(&acct.0, "sessionKey=abc").unwrap();
        save_cookie(&acct.0, "").unwrap();
        assert_eq!(load_cookie(&acct.0), None);
    }

    #[test]
    fn missing_part_reads_as_none() {
        let acct = TestAccount::new();
        let long = synthetic_cookie(4000);
        save_cookie(&acct.0, &long).unwrap();
        {
            let _guard = cred_lock();
            part_entry(&acct.0, 2).unwrap().delete_credential().unwrap();
        }
        assert_eq!(load_cookie(&acct.0), None);
    }
}
