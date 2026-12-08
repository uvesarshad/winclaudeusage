//! E1: in-app sign-in. Opens a claude.ai login window; when the session cookie
//! appears, captures the full cookie string, saves it and closes the window.
//! Pasting the cookie in the flyout stays as the fallback.
//!
//! FROZEN CONTRACT (wave 0): `start`.
//!
//! # How it works
//!
//! 1. `start` is called from a *synchronous* command, i.e. on the main thread
//!    inside a WebView2 callback. Creating a WebView2 window or reading its
//!    cookies there deadlocks (wry#583), so `start` only focuses an existing
//!    window or prepares the profile folder, then hands everything else to a
//!    dedicated background thread (`signin` thread). That thread's tauri calls
//!    are dispatched to the main thread by tauri itself.
//! 2. The thread builds a normal decorated window (`SIGNIN_LABEL`) on
//!    `about:blank`, wipes the embedded profile (so a leftover session from an
//!    earlier sign-in, possibly another account, is never re-captured), then
//!    navigates to `https://claude.ai/login`.
//! 3. Every second it reads the window's cookies for `https://claude.ai/`
//!    (WebView2's cookie manager returns HttpOnly cookies such as `sessionKey`).
//!    Once a non-empty `sessionKey` exists it waits up to `ORG_GRACE` for
//!    `lastActiveOrg` (claude.ai sets it just after login), then builds the
//!    `Cookie` header string from every claude.ai cookie, hands it to
//!    `Engine::cookie_captured` (saves + refetches), wipes the profile again and
//!    closes the window.
//! 4. Polling stops when the window is closed by the user, or after
//!    `MAX_WAIT`, when the window is closed for them.
//!
//! Cookie names/values are never logged; only "sign-in cookie captured" and
//! failures are.
//!
//! # Security
//!
//! The window shows remote content, so it gets no IPC: the only capability
//! (`capabilities/default.json`) is scoped to the flyout window. Top-level
//! navigation is limited to https (plus `about:blank`). Popups are allowed only
//! for the Google/Apple account hosts (OAuth popups need `window.opener`);
//! other https links open in the default browser when they pass the same
//! allow-list as the flyout's `open_url`, everything else is refused.
//!
//! # Profile
//!
//! The window uses its own WebView2 data directory,
//! `%LOCALAPPDATA%\ClaudeUsageBar\signin-webview`, separate from the flyout's
//! default profile, so the claude.ai session lives only here and the flyout
//! (which runs the app UI with IPC) never holds claude.ai cookies. The profile is
//! wiped before every sign-in and right after a successful capture, so the
//! claude.ai session is not kept on disk between sign-ins. Because of that, the
//! app's "Clear cookie" does not need to sign this profile out. If a sign-in
//! window is abandoned mid-way, whatever it left behind stays on disk until the
//! next sign-in wipes it (follow-up: have `clear_cookie` delete the folder too).
//!
//! # Google sign-in caveat
//!
//! Google may refuse to sign in inside embedded browsers ("This browser or app
//! may not be secure"). Email sign-in (code or link entered in this window)
//! works. If sign-in here fails, the user can still paste the cookie from their
//! normal browser.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

use crate::commands::is_openable;
use crate::engine::Engine;
use crate::store;

pub const SIGNIN_LABEL: &str = "signin";

const TITLE: &str = "Sign in to Claude — ClaudeUsageBar";
const SAVE_FAILED_TITLE: &str =
    "Signed in, but the cookie couldn't be saved — paste it in ClaudeUsageBar instead";
const LOGIN_URL: &str = "https://claude.ai/login";
const COOKIE_URL: &str = "https://claude.ai/";
const PROFILE_DIR: &str = "signin-webview";

const SESSION_COOKIE: &str = "sessionKey";
const ORG_COOKIE: &str = "lastActiveOrg";

/// How often the window's cookies are read.
const POLL_EVERY: Duration = Duration::from_secs(1);
/// How long to wait for `lastActiveOrg` once `sessionKey` exists.
const ORG_GRACE: Duration = Duration::from_secs(5);
/// Give up (and close the window) after this long.
const MAX_WAIT: Duration = Duration::from_secs(15 * 60);
/// How long to wait for a profile wipe to take effect.
const WIPE_WAIT: Duration = Duration::from_secs(3);
const WIPE_STEP: Duration = Duration::from_millis(100);

/// Hosts whose popups are allowed to open inside the embedded profile.
const AUTH_POPUP_HOSTS: &[&str] = &["accounts.google.com", "appleid.apple.com"];

/// A sign-in thread is building the window (it isn't registered yet).
static OPENING: AtomicBool = AtomicBool::new(false);
/// Bumped per sign-in; a poller whose generation is stale stops.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Open the sign-in window, or focus it if it is already open.
pub fn start(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(SIGNIN_LABEL) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }
    if OPENING.swap(true, Ordering::SeqCst) {
        return Ok(()); // a click a moment ago is already opening it
    }
    let opened = (|| {
        let dir = store::local_dir().join(PROFILE_DIR);
        std::fs::create_dir_all(&dir).map_err(|e| {
            log::error!("sign-in: couldn't create the profile folder: {e}");
            "Couldn't open the sign-in window (profile folder not writable)".to_string()
        })?;
        let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let app = app.clone();
        thread::Builder::new()
            .name("signin".into())
            .spawn(move || run(app, dir, generation))
            .map(|_| ())
            .map_err(|e| {
                log::error!("sign-in: couldn't start the sign-in thread: {e}");
                "Couldn't open the sign-in window".to_string()
            })
    })();
    if opened.is_err() {
        OPENING.store(false, Ordering::SeqCst);
    }
    opened
}

// ------------------------------------------------------------ background thread

fn run(app: AppHandle, dir: PathBuf, generation: u64) {
    let built = build_window(&app, dir);
    OPENING.store(false, Ordering::SeqCst);
    let win = match built {
        Ok(w) => w,
        Err(e) => {
            log::error!("sign-in: couldn't open the sign-in window: {e}");
            return;
        }
    };
    let stale = wipe_profile(&win);
    if let Err(e) = win.navigate(Url::parse(LOGIN_URL).expect("static URL")) {
        log::error!("sign-in: couldn't load the login page: {e}");
        return;
    }
    poll(&app, generation, stale.as_deref());
}

fn build_window(app: &AppHandle, dir: PathBuf) -> tauri::Result<WebviewWindow> {
    let blank = Url::parse("about:blank").expect("static URL");
    let opener = app.clone();
    WebviewWindowBuilder::new(app, SIGNIN_LABEL, WebviewUrl::External(blank))
        .title(TITLE)
        .inner_size(480.0, 720.0)
        .min_inner_size(360.0, 480.0)
        .resizable(true)
        .decorations(true)
        .center()
        .focused(true)
        .data_directory(dir)
        .on_navigation(navigation_allowed)
        .on_new_window(move |url, _features| match popup_action(&url) {
            PopupAction::Allow => NewWindowResponse::Allow,
            PopupAction::OpenExternally => {
                if let Err(e) = opener.opener().open_url(url.as_str(), None::<&str>) {
                    log::warn!("sign-in: couldn't open a link in the browser: {e}");
                }
                NewWindowResponse::Deny
            }
            PopupAction::Deny => NewWindowResponse::Deny,
        })
        .build()
}

fn poll(app: &AppHandle, generation: u64, stale: Option<&str>) {
    let started = Instant::now();
    let mut session_seen: Option<Instant> = None;
    let mut read_error_logged = false;
    loop {
        thread::sleep(POLL_EVERY);
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        let Some(win) = app.get_webview_window(SIGNIN_LABEL) else {
            return; // closed by the user
        };
        if started.elapsed() >= MAX_WAIT {
            log::info!("sign-in: timed out, closing the sign-in window");
            let _ = win.close();
            return;
        }
        let pairs = match read_cookies(&win) {
            Ok(p) => p,
            Err(e) => {
                if !read_error_logged {
                    log::warn!("sign-in: couldn't read cookies: {e}");
                    read_error_logged = true;
                }
                continue;
            }
        };
        let now = Instant::now();
        match readiness(&pairs, stale, session_seen.map(|t| now - t)) {
            Readiness::SignedOut => session_seen = None,
            Readiness::WaitingForOrg => {
                session_seen.get_or_insert(now);
            }
            Readiness::Ready => {
                let header = cookie_header(&pairs);
                match Engine::get(app).cookie_captured(&header) {
                    Ok(()) => {
                        log::info!("sign-in cookie captured");
                        wipe_profile(&win);
                        let _ = win.close();
                    }
                    Err(e) => {
                        log::error!("sign-in: couldn't save the captured cookie: {e}");
                        let _ = win.set_title(SAVE_FAILED_TITLE);
                    }
                }
                return;
            }
        }
    }
}

fn read_cookies(win: &WebviewWindow) -> tauri::Result<Vec<(String, String)>> {
    let url = Url::parse(COOKIE_URL).expect("static URL");
    Ok(win
        .cookies_for_url(url)?
        .iter()
        .map(|c| (c.name().to_string(), c.value().to_string()))
        .collect())
}

/// Clear the embedded profile (cookies, storage, cache) and wait briefly until
/// the claude.ai session cookie is gone. Returns the session value that was
/// still present if the wipe didn't take effect in time, so it's never
/// mistaken for a fresh sign-in.
fn wipe_profile(win: &WebviewWindow) -> Option<String> {
    if let Err(e) = win.clear_all_browsing_data() {
        // Old WebView2 runtimes lack ClearBrowsingDataAll: delete cookies instead.
        log::warn!("sign-in: couldn't clear the sign-in profile ({e}); deleting cookies");
        if let Ok(url) = Url::parse(COOKIE_URL) {
            if let Ok(cookies) = win.cookies_for_url(url) {
                for c in cookies {
                    let _ = win.delete_cookie(c);
                }
            }
        }
    }
    let deadline = Instant::now() + WIPE_WAIT;
    loop {
        let session = read_cookies(win)
            .ok()
            .and_then(|pairs| session_value(&pairs, None).map(str::to_string));
        if session.is_none() || Instant::now() >= deadline {
            if session.is_some() {
                log::warn!("sign-in: an old session survived the profile wipe; ignoring it");
            }
            return session;
        }
        thread::sleep(WIPE_STEP);
    }
}

// ------------------------------------------------------------------ pure logic

#[derive(Debug, PartialEq, Eq)]
enum Readiness {
    /// No usable `sessionKey` yet.
    SignedOut,
    /// `sessionKey` is there; give `lastActiveOrg` a moment to appear.
    WaitingForOrg,
    /// Capture now.
    Ready,
}

/// Decide whether the cookies are ready to capture. `stale` is a session value
/// left over from before this sign-in (never captured). `waited` is how long a
/// usable session has been seen without `lastActiveOrg` (None = first sighting).
fn readiness(
    pairs: &[(String, String)],
    stale: Option<&str>,
    waited: Option<Duration>,
) -> Readiness {
    if session_value(pairs, stale).is_none() {
        return Readiness::SignedOut;
    }
    let has_org = pairs
        .iter()
        .any(|(n, v)| n == ORG_COOKIE && !v.trim().is_empty());
    if has_org || waited.is_some_and(|w| w >= ORG_GRACE) {
        Readiness::Ready
    } else {
        Readiness::WaitingForOrg
    }
}

/// First non-empty `sessionKey` value that isn't `stale`.
fn session_value<'a>(pairs: &'a [(String, String)], stale: Option<&str>) -> Option<&'a str> {
    pairs
        .iter()
        .filter(|(n, _)| n == SESSION_COOKIE)
        .map(|(_, v)| v.trim())
        .find(|v| !v.is_empty() && Some(*v) != stale)
}

/// Build a `Cookie` header value ("a=1; b=2") from (name, value) pairs. Keeps
/// the first cookie of each name, drops empty values and anything that would
/// break the header (separators or control characters).
fn cookie_header(pairs: &[(String, String)]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut parts: Vec<String> = Vec::new();
    for (name, value) in pairs {
        let (name, value) = (name.trim(), value.trim());
        let bad = |s: &str| s.chars().any(|c| c == ';' || c.is_control());
        if name.is_empty() || value.is_empty() || name.contains('=') || bad(name) || bad(value) {
            continue;
        }
        if seen.contains(&name) {
            continue;
        }
        seen.push(name);
        parts.push(format!("{name}={value}"));
    }
    parts.join("; ")
}

/// Top-level navigation: https anywhere (login, Google/Apple, Cloudflare
/// checks) plus `about:blank`; no http, file, data or app-protocol links.
fn navigation_allowed(url: &Url) -> bool {
    url.scheme() == "https" || url.as_str() == "about:blank"
}

#[derive(Debug, PartialEq, Eq)]
enum PopupAction {
    Allow,
    OpenExternally,
    Deny,
}

fn popup_action(url: &Url) -> PopupAction {
    if url.scheme() != "https" {
        return PopupAction::Deny;
    }
    if url
        .host_str()
        .is_some_and(|h| AUTH_POPUP_HOSTS.contains(&h))
    {
        return PopupAction::Allow;
    }
    if is_openable(url.as_str()) {
        PopupAction::OpenExternally
    } else {
        PopupAction::Deny
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn header_joins_pairs_in_order() {
        let p = pairs(&[
            ("sessionKey", "sk-1"),
            ("lastActiveOrg", "org"),
            ("cf_clearance", "x=y"),
        ]);
        assert_eq!(
            cookie_header(&p),
            "sessionKey=sk-1; lastActiveOrg=org; cf_clearance=x=y"
        );
    }

    #[test]
    fn header_keeps_first_of_duplicate_names() {
        let p = pairs(&[("a", "1"), ("a", "2"), ("b", "3")]);
        assert_eq!(cookie_header(&p), "a=1; b=3");
    }

    #[test]
    fn header_drops_empty_and_unsafe_pairs() {
        let p = pairs(&[
            ("", "v"),
            ("empty", ""),
            ("semi", "a;b"),
            ("crlf", "a\r\nX: y"),
            ("n=x", "v"),
            ("ok", " v "),
        ]);
        assert_eq!(cookie_header(&p), "ok=v");
    }

    #[test]
    fn header_of_nothing_is_empty() {
        assert_eq!(cookie_header(&[]), "");
    }

    #[test]
    fn signed_out_without_session() {
        let p = pairs(&[("lastActiveOrg", "org"), ("sessionKey", " ")]);
        assert_eq!(readiness(&p, None, None), Readiness::SignedOut);
    }

    #[test]
    fn stale_session_is_ignored() {
        let p = pairs(&[("sessionKey", "old"), ("lastActiveOrg", "org")]);
        assert_eq!(readiness(&p, Some("old"), None), Readiness::SignedOut);
        assert_eq!(readiness(&p, Some("other"), None), Readiness::Ready);
    }

    #[test]
    fn ready_at_once_when_org_present() {
        let p = pairs(&[("sessionKey", "sk"), ("lastActiveOrg", "org")]);
        assert_eq!(readiness(&p, None, None), Readiness::Ready);
    }

    #[test]
    fn waits_for_org_then_gives_up_waiting() {
        let p = pairs(&[("sessionKey", "sk")]);
        assert_eq!(readiness(&p, None, None), Readiness::WaitingForOrg);
        assert_eq!(
            readiness(&p, None, Some(Duration::from_secs(4))),
            Readiness::WaitingForOrg
        );
        assert_eq!(readiness(&p, None, Some(ORG_GRACE)), Readiness::Ready);
    }

    #[test]
    fn navigation_only_https_or_blank() {
        let ok = |s: &str| navigation_allowed(&Url::parse(s).unwrap());
        assert!(ok("https://claude.ai/login"));
        assert!(ok("https://accounts.google.com/o/oauth2"));
        assert!(ok("about:blank"));
        assert!(!ok("http://claude.ai/login"));
        assert!(!ok("file:///C:/Windows/win.ini"));
        assert!(!ok("claude://open"));
        assert!(!ok("data:text/html,hi"));
    }

    #[test]
    fn popups_by_host() {
        let act = |s: &str| popup_action(&Url::parse(s).unwrap());
        assert_eq!(
            act("https://accounts.google.com/gsi/select"),
            PopupAction::Allow
        );
        assert_eq!(act("https://appleid.apple.com/auth"), PopupAction::Allow);
        assert_eq!(
            act("https://www.anthropic.com/legal/privacy"),
            PopupAction::OpenExternally
        );
        assert_eq!(act("https://evil.example/"), PopupAction::Deny);
        assert_eq!(act("http://accounts.google.com/"), PopupAction::Deny);
        assert_eq!(act("about:blank"), PopupAction::Deny);
    }
}
