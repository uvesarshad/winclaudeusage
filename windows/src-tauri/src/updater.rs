//! Auto-updater on the fork's GitHub Releases (tauri-plugin-updater, signed).
//!
//! **Endpoint:** `plugins.updater.endpoints` in `tauri.conf.json` points at the
//! fork's `releases/latest/download/latest.json` (the manifest `tauri build`
//! emits with `createUpdaterArtifacts`). Until the fork exists the URL holds an
//! `OWNER` placeholder, and the check is skipped (no request, no log noise).
//!
//! **Signing:** every update is verified against the public key in
//! `tauri.conf.json`. The private key lives outside the repo at
//! `%USERPROFILE%\.tauri\claudeusagebar-windows-updater.key`, its password in
//! `%USERPROFILE%\.tauri\claudeusagebar-windows-updater.key.password`. Release
//! builds must set `TAURI_SIGNING_PRIVATE_KEY` (key contents or path) and
//! `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in the environment so the bundler signs
//! the installer and writes the `.sig` files referenced by `latest.json`.
//!
//! Checks never surface errors to the user (logged at info); debug builds skip
//! the check entirely. Install progress is pushed to the UI through
//! `update_install` on the engine, throttled to ~10 updates per second.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use log::info;
use tauri::AppHandle;
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::engine::Engine;

/// The update found by the last successful `check`, kept for `install`.
static PENDING: Mutex<Option<Update>> = Mutex::new(None);

/// Minimum gap between progress pushes to the UI.
const PROGRESS_THROTTLE: Duration = Duration::from_millis(100);

fn pending() -> std::sync::MutexGuard<'static, Option<Update>> {
    PENDING.lock().unwrap_or_else(|p| p.into_inner())
}

/// Check the release endpoint; `true` when a signed update newer than this build
/// exists (sets `update_install.can_install` via the engine).
pub async fn check(app: &AppHandle) -> bool {
    if cfg!(debug_assertions) || endpoint_is_placeholder(app) {
        return false;
    }
    let found = match app.updater() {
        Ok(updater) => match updater.check().await {
            Ok(found) => found,
            Err(e) => {
                info!("update check failed: {e}");
                None
            }
        },
        Err(e) => {
            info!("updater unavailable: {e}");
            None
        }
    };
    let available = found.is_some();
    if let Some(u) = &found {
        info!("update available: {} -> {}", u.current_version, u.version);
    }
    *pending() = found;
    available
}

/// True while the configured endpoint still holds the fork's `OWNER` placeholder.
fn endpoint_is_placeholder(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.as_array())
        .is_some_and(|eps| {
            eps.iter()
                .any(|e| e.as_str().is_some_and(|s| s.contains("/OWNER/")))
        })
}

/// Download + install the update found by `check`, reporting progress to the
/// engine, then restart. Errors are reported in `update_install.error`.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let engine = Engine::get(app);
    let Some(update) = pending().clone() else {
        let msg = "No update available".to_string();
        engine.set_update_install(|u| {
            u.installing = false;
            u.progress = None;
            u.error = Some(msg.clone());
        });
        return Err(msg);
    };
    if engine.snapshot().update_install.installing {
        return Ok(());
    }

    info!("installing update {}", update.version);
    engine.set_update_install(|u| {
        u.installing = true;
        u.progress = Some(0.0);
        u.error = None;
    });

    let mut downloaded: u64 = 0;
    let mut last_push: Option<Instant> = None;
    let progress_engine = engine.clone();
    let finish_engine = engine.clone();
    let result = update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let Some(total) = total.filter(|t| *t > 0) else {
                    return;
                };
                if last_push.is_some_and(|t| t.elapsed() < PROGRESS_THROTTLE) {
                    return;
                }
                last_push = Some(Instant::now());
                let fraction = (downloaded as f64 / total as f64).clamp(0.0, 1.0);
                progress_engine.set_update_install(|u| u.progress = Some(fraction));
            },
            || finish_engine.set_update_install(|u| u.progress = Some(1.0)),
        )
        .await;

    match result {
        Ok(()) => {
            // On Windows the installer usually exits the app itself; restart covers the rest.
            info!("update installed; restarting");
            app.restart()
        }
        Err(e) => {
            info!("update install failed: {e}");
            let msg = short_error(&e.to_string());
            engine.set_update_install(|u| {
                u.installing = false;
                u.progress = None;
                u.error = Some(msg.clone());
            });
            Err(msg)
        }
    }
}

/// A one-line, bounded message for the UI.
fn short_error(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or("").trim();
    if line.is_empty() {
        return "Update failed".into();
    }
    let mut msg: String = line.chars().take(120).collect();
    if line.chars().count() > 120 {
        msg.push('…');
    }
    format!("Update failed: {msg}")
}

#[cfg(test)]
mod tests {
    use super::short_error;

    #[test]
    fn short_error_is_one_bounded_line() {
        assert_eq!(short_error(""), "Update failed");
        assert_eq!(short_error("boom\nstack"), "Update failed: boom");
        let long = "x".repeat(500);
        let s = short_error(&long);
        assert!(s.ends_with('…'));
        assert!(s.chars().count() < 140);
    }
}
