//! On-disk JSON: settings + internal state in %APPDATA%\ClaudeUsageBar, usage
//! history in %LOCALAPPDATA%\ClaudeUsageBar. Writes are atomic (temp + rename).
//! A corrupt file is renamed to `*.corrupt` and defaults are used.
//!
//! Behaviour notes:
//! - A missing file is normal (first run) and silently yields defaults.
//! - A file that exists but cannot be *read* (e.g. briefly locked by antivirus)
//!   also yields defaults but is left in place, so it is not lost.
//! - A file that cannot be *parsed* is moved to `<name>.corrupt` (replacing an
//!   older `.corrupt`), a warning is logged, and defaults are returned. The next
//!   save writes a fresh file.
//! - Saves write `<name>.<uuid>.tmp` in the same directory, fsync it, then
//!   `rename` over the target (same volume, so the swap is atomic on NTFS). The
//!   rename is retried briefly because another process holding the target open
//!   can make it fail transiently on Windows.
//! - If %APPDATA% / %LOCALAPPDATA% are unset, the user profile's usual
//!   AppData paths are used, then the temp dir as a last resort.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use cub_core::settings::{Persisted, Settings};
use cub_core::state::HistoryPoint;
use serde::de::DeserializeOwned;
use serde::Serialize;

const APP_DIR: &str = "ClaudeUsageBar";
const SETTINGS_FILE: &str = "settings.json";
const STATE_FILE: &str = "state.json";
const HISTORY_FILE: &str = "history.json";

/// %APPDATA%\ClaudeUsageBar (created on demand).
pub fn config_dir() -> PathBuf {
    app_dir("APPDATA", &["AppData", "Roaming"])
}

/// %LOCALAPPDATA%\ClaudeUsageBar (created on demand).
pub fn local_dir() -> PathBuf {
    app_dir("LOCALAPPDATA", &["AppData", "Local"])
}

pub fn load_settings() -> Settings {
    load_json(&config_dir(), SETTINGS_FILE)
}

pub fn save_settings(s: &Settings) -> Result<(), String> {
    save_json(&config_dir(), SETTINGS_FILE, s)
}

pub fn load_persisted() -> Persisted {
    load_json(&config_dir(), STATE_FILE)
}

pub fn save_persisted(p: &Persisted) -> Result<(), String> {
    save_json(&config_dir(), STATE_FILE, p)
}

pub fn load_history() -> Vec<HistoryPoint> {
    load_json(&local_dir(), HISTORY_FILE)
}

pub fn save_history(h: &[HistoryPoint]) -> Result<(), String> {
    save_json(&local_dir(), HISTORY_FILE, h)
}

/// `<base>\ClaudeUsageBar`, where `<base>` comes from `env_var`, falling back to
/// `%USERPROFILE%\<fallback...>`, then the temp dir. Creates the directory.
fn app_dir(env_var: &str, profile_fallback: &[&str]) -> PathBuf {
    let base = non_empty_env(env_var)
        .or_else(|| {
            non_empty_env("USERPROFILE").map(|home| {
                let mut p = home;
                for part in profile_fallback {
                    p.push(part);
                }
                p
            })
        })
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join(APP_DIR);
    if let Err(e) = fs::create_dir_all(&dir) {
        log::warn!("store: cannot create {}: {e}", dir.display());
    }
    dir
}

fn non_empty_env(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Load `dir/name`, returning defaults when missing, unreadable or corrupt
/// (corrupt files are moved aside to `name.corrupt`).
fn load_json<T: DeserializeOwned + Default>(dir: &Path, name: &str) -> T {
    let path = dir.join(name);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == ErrorKind::NotFound => return T::default(),
        Err(e) => {
            log::warn!("store: cannot read {name}: {e}; using defaults");
            return T::default();
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            let aside = dir.join(format!("{name}.corrupt"));
            match fs::rename(&path, &aside) {
                Ok(()) => log::warn!(
                    "store: {name} is corrupt ({e}); moved to {name}.corrupt, using defaults"
                ),
                Err(re) => log::warn!(
                    "store: {name} is corrupt ({e}); could not move it aside ({re}), using defaults"
                ),
            }
            T::default()
        }
    }
}

/// Atomically write `value` as pretty JSON to `dir/name` (temp file + rename).
fn save_json<T: Serialize + ?Sized>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    let json =
        serde_json::to_string_pretty(value).map_err(|e| format!("cannot serialise {name}: {e}"))?;
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;

    let target = dir.join(name);
    let tmp = dir.join(format!("{name}.{}.tmp", uuid::Uuid::new_v4().simple()));
    let result = write_and_sync(&tmp, json.as_bytes())
        .map_err(|e| format!("cannot write {name}: {e}"))
        .and_then(|()| {
            rename_with_retry(&tmp, &target).map_err(|e| format!("cannot replace {name}: {e}"))
        });
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn write_and_sync(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = fs::File::create(path)?;
    f.write_all(bytes)?;
    f.write_all(b"\n")?;
    f.sync_all()
}

fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    const ATTEMPTS: u32 = 5;
    let mut attempt = 1;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if attempt < ATTEMPTS && e.kind() != ErrorKind::NotFound => {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use cub_core::settings::{AccountRecord, Appearance};

    /// A unique scratch dir under the system temp dir; removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("cub-store-test-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&p).unwrap();
            TempDir(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn file_names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn missing_file_gives_defaults() {
        let d = TempDir::new();
        let s: Settings = load_json(&d.0, SETTINGS_FILE);
        assert_eq!(s, Settings::default());
        let p: Persisted = load_json(&d.0, STATE_FILE);
        assert_eq!(p, Persisted::default());
        let h: Vec<HistoryPoint> = load_json(&d.0, HISTORY_FILE);
        assert!(h.is_empty());
        assert!(file_names(&d.0).is_empty(), "loading must not create files");
    }

    #[test]
    fn settings_round_trip_pretty_and_no_temp_left() {
        let d = TempDir::new();
        let s = Settings {
            pace_marker: true,
            appearance: Appearance::Dark,
            alert_thresholds: vec![10, 80],
            tracked_component_ids: Some(vec!["abc".into()]),
            ..Settings::default()
        };
        save_json(&d.0, SETTINGS_FILE, &s).unwrap();
        let text = fs::read_to_string(d.0.join(SETTINGS_FILE)).unwrap();
        assert!(
            text.contains("\n  \"paceMarker\": true"),
            "pretty camelCase JSON: {text}"
        );
        let back: Settings = load_json(&d.0, SETTINGS_FILE);
        assert_eq!(back, s);
        assert_eq!(file_names(&d.0), vec![SETTINGS_FILE.to_string()]);
    }

    #[test]
    fn overwrite_replaces_previous_content() {
        let d = TempDir::new();
        let mut p = Persisted {
            last_notified_threshold: 50,
            accounts: vec![AccountRecord {
                id: "a1".into(),
                label: "Work".into(),
            }],
            active_account_id: Some("a1".into()),
            ..Persisted::default()
        };
        save_json(&d.0, STATE_FILE, &p).unwrap();
        p.last_notified_threshold = 90;
        p.accounts.clear();
        p.active_account_id = None;
        save_json(&d.0, STATE_FILE, &p).unwrap();
        let back: Persisted = load_json(&d.0, STATE_FILE);
        assert_eq!(back, p);
        assert_eq!(file_names(&d.0), vec![STATE_FILE.to_string()]);
    }

    #[test]
    fn history_round_trip() {
        let d = TempDir::new();
        let h = vec![
            HistoryPoint {
                at: Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap(),
                session: Some(12),
                weekly: 40,
            },
            HistoryPoint {
                at: Utc.with_ymd_and_hms(2026, 1, 2, 4, 0, 0).unwrap(),
                session: None,
                weekly: 41,
            },
        ];
        save_json(&d.0, HISTORY_FILE, h.as_slice()).unwrap();
        let back: Vec<HistoryPoint> = load_json(&d.0, HISTORY_FILE);
        assert_eq!(back, h);
    }

    #[test]
    fn corrupt_file_is_moved_aside_and_defaults_used() {
        let d = TempDir::new();
        fs::write(d.0.join(SETTINGS_FILE), "{ not json").unwrap();
        let s: Settings = load_json(&d.0, SETTINGS_FILE);
        assert_eq!(s, Settings::default());
        assert!(!d.0.join(SETTINGS_FILE).exists());
        assert_eq!(
            fs::read_to_string(d.0.join("settings.json.corrupt")).unwrap(),
            "{ not json"
        );

        // A second corrupt file replaces the older .corrupt copy.
        fs::write(d.0.join(SETTINGS_FILE), r#"{"paceMarker":tru"#).unwrap();
        let _: Settings = load_json(&d.0, SETTINGS_FILE);
        assert_eq!(
            fs::read_to_string(d.0.join("settings.json.corrupt")).unwrap(),
            r#"{"paceMarker":tru"#
        );

        // Saving afterwards writes a fresh, loadable file.
        save_json(&d.0, SETTINGS_FILE, &Settings::default()).unwrap();
        let again: Settings = load_json(&d.0, SETTINGS_FILE);
        assert_eq!(again, Settings::default());
    }

    #[test]
    fn partial_file_fills_defaults() {
        let d = TempDir::new();
        fs::write(d.0.join(STATE_FILE), r#"{"pinTipDismissed":true}"#).unwrap();
        let p: Persisted = load_json(&d.0, STATE_FILE);
        assert!(p.pin_tip_dismissed);
        assert_eq!(p.last_notified_threshold, 0);
        assert!(d.0.join(STATE_FILE).exists());
    }

    #[test]
    fn save_creates_missing_dir() {
        let d = TempDir::new();
        let nested = d.0.join("a").join("b");
        save_json(&nested, SETTINGS_FILE, &Settings::default()).unwrap();
        assert!(nested.join(SETTINGS_FILE).exists());
    }
}
