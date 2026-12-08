//! R1 fallback: issue a claude.ai GET from a hidden WebView2 (looks like Edge to
//! Cloudflare) when the plain HTTP client gets a challenge.
//!
//! FROZEN CONTRACT (wave 0): `get_json`.
//!
//! # How it works
//! 1. Calls are serialised by one async mutex: one request at a time, each with an
//!    overall budget of [`OVERALL_TIMEOUT`] (~30 s).
//! 2. A hidden window labelled [`WEBFETCH_LABEL`] (not visible, no taskbar entry,
//!    no capability, so the remote page gets no IPC) is created on first use and
//!    reused. It shares the app's WebView2 profile, so a `cf_clearance` cookie the
//!    webview earns persists across runs.
//! 3. The pasted cookie's `name=value` pairs are written into WebView2's cookie
//!    manager for `.claude.ai` (`ICoreWebView2_2::CookieManager` →
//!    `CreateCookie` / `AddOrUpdateCookie`). Cloudflare's own cookies
//!    (`cf_clearance`, `__cf_bm`, `_cfuvid`, …) are *not* copied: they are bound to
//!    the browser that earned them, and overwriting the webview's own clearance
//!    with the user's browser one would re-trigger the challenge every time.
//! 4. A small state machine then drives the page, probing it with `ExecuteScript`:
//!    - not on `https://claude.ai` (fresh window is on `about:blank`) → navigate to
//!      `https://claude.ai/` so Cloudflare can run its challenge in a real engine;
//!    - on a challenge page (`_cf_chl_opt`, "Just a moment" title, challenge
//!      script) → wait; the challenge reloads the page itself when it clears;
//!    - on a claude.ai page → start `fetch(url, {credentials: "include"})`. The
//!      script returns at once (ExecuteScript does not await promises); the
//!      promise stores `{status, contentType, cfMitigated, body}` as a JSON string
//!      in `window.__cubResults[id]`, which is polled with further ExecuteScript
//!      calls. If the page navigates meanwhile, the store vanishes ("gone") and the
//!      loop starts over.
//! 5. The fetched response is mapped with `api::classify`, exactly like the HTTP
//!    path. A challenged fetch triggers one more navigation (rate-limited) and the
//!    loop continues until the budget runs out, then returns `Challenge` (or
//!    `Network("webview timeout")` if no challenge was ever seen).
//!
//! All WebView2 COM calls run inside `WebviewWindow::with_webview`, which executes
//! on the main (UI) thread that wry requires; results come back through tokio
//! oneshot channels, each with its own timeout, so nothing here blocks the UI
//! thread. The controller is made visible (inside the still-hidden window) during a
//! call so Chromium does not throttle the challenge's timers, and hidden again
//! afterwards. Nothing about the cookie, URL or body is logged.
//!
//! # Verifying at runtime
//! Unit tests cover the pure helpers only. To exercise the WebView path, run the
//! app with `CUB_FORCE_WEBFETCH=1` (api.rs then routes every claude.ai request
//! here) and paste a dummy cookie such as `sessionKey=invalid`: within a few
//! seconds the app must show "Cookie expired" (the fetch came back 401/403 JSON →
//! `Unauthorized`), not hang or report a network error. With a real cookie the
//! usage must load. The log shows `claude.ai <kind> (webview): …` lines.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use log::{debug, info};
use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::{oneshot, Mutex};
use tokio::time::{sleep, timeout_at, Instant};
use webview2_com::ExecuteScriptCompletedHandler;
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_2;
use windows::core::{Interface, HSTRING};

use crate::api::{self, ApiError};

/// Label of the hidden window used for fallback requests (never shown).
pub const WEBFETCH_LABEL: &str = "webfetch";

/// Budget for one `get_json` call, window creation included.
const OVERALL_TIMEOUT: Duration = Duration::from_secs(30);
/// Budget for one round trip to the UI thread (script, cookie write, navigate).
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// Minimum gap between two navigations to claude.ai within one call.
const RENAVIGATE_AFTER: Duration = Duration::from_secs(10);
/// Give up on an in-flight page fetch after this long and re-probe.
const FETCH_WAIT: Duration = Duration::from_secs(15);
const HOME_URL: &str = "https://claude.ai/";
const ORIGIN: &str = "https://claude.ai";
const COOKIE_DOMAIN: &str = ".claude.ai";

/// Cloudflare-owned cookies: bound to the browser that earned them; never copied.
const CLOUDFLARE_COOKIES: &[&str] = &["cf_clearance", "__cf_bm", "_cfuvid", "__cflb", "__cfruid"];

static LOCK: Mutex<()> = Mutex::const_new(());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// GET `url` (a claude.ai API URL) from a hidden WebView2 window carrying `cookie`,
/// and return the parsed JSON body. Status mapping matches `api::ApiError`.
pub async fn get_json(app: &AppHandle, url: &str, cookie: &str) -> Result<Value, ApiError> {
    let _one_at_a_time = LOCK.lock().await;
    let kind = api::kind_of(url);
    let deadline = Instant::now() + OVERALL_TIMEOUT;
    let mut ctx = Ctx::default();

    let window = match window(app).await {
        Ok(w) => w,
        Err(e) => {
            info!("webfetch {kind}: window unavailable: {e}");
            return Err(ApiError::Network("webview unavailable".into()));
        }
    };
    let _ = set_visible(&window, true).await;
    let result = match timeout_at(deadline, run(&window, url, cookie, &mut ctx)).await {
        Ok(r) => r,
        Err(_) => {
            info!(
                "webfetch {kind}: timed out (challenge seen: {})",
                ctx.saw_challenge
            );
            Err(if ctx.saw_challenge {
                ApiError::Challenge
            } else {
                ApiError::Network("webview timeout".into())
            })
        }
    };
    let _ = set_visible(&window, false).await;
    result
}

#[derive(Default)]
struct Ctx {
    saw_challenge: bool,
}

/// What the probe script reports about the current page.
#[derive(Debug, PartialEq)]
struct PageState {
    origin: String,
    ready: String,
    challenged: bool,
}

/// One finished page fetch, as stored by [`fetch_script`].
#[derive(Debug, PartialEq)]
enum Outcome {
    Response {
        status: u16,
        content_type: String,
        cf_mitigated: String,
        body: String,
    },
    /// `fetch` rejected (offline, aborted, blocked).
    Failed,
}

/// Result of one poll of `window.__cubResults[id]`.
#[derive(Debug, PartialEq)]
enum Poll {
    Pending,
    /// The page navigated away; the result store is gone.
    Gone,
    Done(Outcome),
}

async fn run(
    window: &WebviewWindow,
    url: &str,
    cookie: &str,
    ctx: &mut Ctx,
) -> Result<Value, ApiError> {
    let kind = api::kind_of(url);
    let pairs = cookie_pairs(cookie);
    if let Err(e) = inject_cookies(window, pairs).await {
        info!("webfetch {kind}: cookie injection failed: {e}");
        return Err(ApiError::Network("webview cookie injection failed".into()));
    }

    let mut last_nav: Option<Instant> = None;
    loop {
        let state = match exec(window, PROBE_JS.to_string())
            .await
            .ok()
            .and_then(|r| parse_probe(&r))
        {
            Some(s) => s,
            None => {
                // Mid-navigation or not ready yet.
                sleep(Duration::from_millis(300)).await;
                continue;
            }
        };

        if state.origin != ORIGIN {
            if last_nav.is_none_or(|t| t.elapsed() >= RENAVIGATE_AFTER) {
                debug!("webfetch {kind}: navigating to claude.ai");
                if let Err(e) = navigate(window, HOME_URL).await {
                    info!("webfetch {kind}: navigate failed: {e}");
                }
                last_nav = Some(Instant::now());
            }
            sleep(Duration::from_millis(400)).await;
            continue;
        }
        if state.challenged {
            if !ctx.saw_challenge {
                debug!("webfetch {kind}: waiting for the Cloudflare check");
            }
            ctx.saw_challenge = true;
            sleep(Duration::from_millis(500)).await;
            continue;
        }
        if state.ready == "loading" {
            sleep(Duration::from_millis(250)).await;
            continue;
        }

        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        if exec(window, fetch_script(id, url)).await.is_err() {
            sleep(Duration::from_millis(300)).await;
            continue;
        }
        let started = Instant::now();
        let outcome = loop {
            sleep(Duration::from_millis(150)).await;
            if started.elapsed() > FETCH_WAIT {
                break None;
            }
            match exec(window, poll_script(id))
                .await
                .ok()
                .map(|r| parse_poll(&r))
            {
                Some(Poll::Done(o)) => break Some(o),
                Some(Poll::Gone) => break None,
                Some(Poll::Pending) | None => continue,
            }
        };
        let Some(outcome) = outcome else { continue };

        match outcome {
            Outcome::Failed => {
                info!("webfetch {kind}: page fetch failed");
                return Err(ApiError::Network("webview fetch failed".into()));
            }
            Outcome::Response {
                status,
                content_type,
                cf_mitigated,
                body,
            } => match api::classify(status, &content_type, &cf_mitigated, body.as_bytes()) {
                Err(ApiError::Challenge) => {
                    // Clearance missing or expired: load the home page again so the
                    // challenge can run, then retry.
                    ctx.saw_challenge = true;
                    debug!("webfetch {kind}: HTTP {status} challenged; reloading claude.ai");
                    if last_nav.is_none_or(|t| t.elapsed() >= RENAVIGATE_AFTER) {
                        let _ = navigate(window, HOME_URL).await;
                        last_nav = Some(Instant::now());
                    } else {
                        sleep(Duration::from_millis(500)).await;
                    }
                }
                r => {
                    debug!("webfetch {kind}: HTTP {status}");
                    return r;
                }
            },
        }
    }
}

// ------------------------------------------------------------ UI-thread calls

/// The hidden window, created on first use.
async fn window(app: &AppHandle) -> Result<WebviewWindow, String> {
    if let Some(w) = app.get_webview_window(WEBFETCH_LABEL) {
        return Ok(w);
    }
    let blank = "about:blank".parse().map_err(|_| "bad url".to_string())?;
    let app = app.clone();
    // `build` blocks until the event loop has created the window; keep it off
    // the async worker.
    tauri::async_runtime::spawn_blocking(move || {
        WebviewWindowBuilder::new(&app, WEBFETCH_LABEL, WebviewUrl::External(blank))
            .title("ClaudeUsageBar")
            .visible(false)
            .skip_taskbar(true)
            .focused(false)
            .inner_size(800.0, 600.0)
            .build()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Run `f` with the webview's `ICoreWebView2` on the UI thread; wait for its result.
async fn on_ui<T, F>(window: &WebviewWindow, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(
            &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
        ) -> Result<T, String>
        + Send
        + 'static,
{
    let (tx, rx) = oneshot::channel();
    window
        .with_webview(move |pw| {
            let _ = tx.send(f(&pw.controller()));
        })
        .map_err(|e| e.to_string())?;
    match tokio::time::timeout(STEP_TIMEOUT, rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err("ui call dropped".into()),
        Err(_) => Err("ui call timed out".into()),
    }
}

async fn set_visible(window: &WebviewWindow, visible: bool) -> Result<(), String> {
    // The top-level window stays hidden; this only tells WebView2 the page is
    // "visible" so Chromium does not throttle the challenge script.
    on_ui(window, move |c| {
        unsafe { c.SetIsVisible(visible) }.map_err(|e| e.to_string())
    })
    .await
}

async fn navigate(window: &WebviewWindow, url: &'static str) -> Result<(), String> {
    on_ui(window, move |c| unsafe {
        let core = c.CoreWebView2().map_err(|e| e.to_string())?;
        core.Navigate(&HSTRING::from(url))
            .map_err(|e| e.to_string())
    })
    .await
}

async fn inject_cookies(
    window: &WebviewWindow,
    pairs: Vec<(String, String)>,
) -> Result<(), String> {
    on_ui(window, move |c| unsafe {
        let core: ICoreWebView2_2 = c
            .CoreWebView2()
            .and_then(|w| w.cast())
            .map_err(|e| e.to_string())?;
        let manager = core.CookieManager().map_err(|e| e.to_string())?;
        let domain = HSTRING::from(COOKIE_DOMAIN);
        let path = HSTRING::from("/");
        let mut skipped = 0usize;
        for (name, value) in &pairs {
            let added = manager
                .CreateCookie(
                    &HSTRING::from(name.as_str()),
                    &HSTRING::from(value.as_str()),
                    &domain,
                    &path,
                )
                .and_then(|cookie| {
                    cookie.SetIsSecure(true)?;
                    manager.AddOrUpdateCookie(&cookie)
                });
            if added.is_err() {
                skipped += 1;
            }
        }
        if skipped > 0 {
            debug!("webfetch: {skipped} cookie pair(s) rejected by WebView2");
        }
        Ok(())
    })
    .await
}

/// Execute `js` in the page; returns ExecuteScript's JSON-encoded result.
async fn exec(window: &WebviewWindow, js: String) -> Result<String, String> {
    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    window
        .with_webview(move |pw| {
            let started = unsafe {
                pw.controller().CoreWebView2().and_then(|core| {
                    let handler =
                        ExecuteScriptCompletedHandler::create(Box::new(move |err, result| {
                            let _ = tx.send(err.map(|_| result).map_err(|e| e.to_string()));
                            Ok(())
                        }));
                    core.ExecuteScript(&HSTRING::from(js), &handler)
                })
            };
            // On failure the handler (and `tx`) is dropped; the receiver sees it.
            let _ = started;
        })
        .map_err(|e| e.to_string())?;
    match tokio::time::timeout(STEP_TIMEOUT, rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err("script not run".into()),
        Err(_) => Err("script timed out".into()),
    }
}

// ------------------------------------------------------------- pure helpers

/// Reports origin, readyState and whether this is a Cloudflare challenge page.
const PROBE_JS: &str = r#"(() => {
  try {
    const title = document.title || "";
    const challenged = !!window._cf_chl_opt
      || /Just a moment|Attention Required/i.test(title)
      || !!document.querySelector('script[src*="challenge-platform"], #challenge-form, #cf-challenge-running');
    return JSON.stringify({ origin: location.origin, ready: document.readyState, challenged });
  } catch (e) {
    return JSON.stringify({ origin: "", ready: "error", challenged: false });
  }
})()"#;

/// Starts the fetch and returns immediately; the promise stores its outcome as a
/// JSON string in `window.__cubResults[id]`.
fn fetch_script(id: u64, url: &str) -> String {
    let url = serde_json::to_string(url).unwrap_or_else(|_| "\"\"".into());
    format!(
        r#"(() => {{
  const store = (window.__cubResults = window.__cubResults || {{}});
  const id = "{id}";
  fetch({url}, {{
    method: "GET",
    credentials: "include",
    cache: "no-store",
    headers: {{ "Accept": "*/*", "Content-Type": "application/json" }}
  }}).then(async (r) => {{
    const body = await r.text();
    store[id] = JSON.stringify({{
      status: r.status,
      contentType: r.headers.get("content-type") || "",
      cfMitigated: r.headers.get("cf-mitigated") || "",
      body
    }});
  }}).catch(() => {{ store[id] = JSON.stringify({{ failed: true }}); }});
  return "started";
}})()"#
    )
}

fn poll_script(id: u64) -> String {
    format!(
        r#"(() => {{
  const store = window.__cubResults;
  if (!store) return "gone";
  const id = "{id}";
  if (!(id in store)) return "pending";
  const v = store[id];
  delete store[id];
  return v;
}})()"#
    )
}

/// ExecuteScript returns the script's value JSON-encoded; our scripts return
/// strings, so unwrap one JSON string layer.
fn script_string(raw: &str) -> Option<String> {
    match serde_json::from_str::<Value>(raw).ok()? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn parse_probe(raw: &str) -> Option<PageState> {
    let v: Value = serde_json::from_str(&script_string(raw)?).ok()?;
    Some(PageState {
        origin: v.get("origin")?.as_str()?.to_string(),
        ready: v
            .get("ready")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        challenged: v
            .get("challenged")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn parse_poll(raw: &str) -> Poll {
    let Some(s) = script_string(raw) else {
        return Poll::Pending;
    };
    match s.as_str() {
        "pending" => return Poll::Pending,
        "gone" => return Poll::Gone,
        _ => {}
    }
    let Ok(v) = serde_json::from_str::<Value>(&s) else {
        return Poll::Pending;
    };
    if v.get("failed").and_then(Value::as_bool) == Some(true) {
        return Poll::Done(Outcome::Failed);
    }
    let text = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match v.get("status").and_then(Value::as_u64) {
        Some(status) => Poll::Done(Outcome::Response {
            status: u16::try_from(status).unwrap_or(0),
            content_type: text("contentType"),
            cf_mitigated: text("cfMitigated"),
            body: text("body"),
        }),
        None => Poll::Done(Outcome::Failed),
    }
}

/// `name=value` pairs of a pasted cookie string, minus Cloudflare's own cookies.
fn cookie_pairs(cookie: &str) -> Vec<(String, String)> {
    cookie
        .split(';')
        .filter_map(|part| {
            let part: String = part.chars().filter(|c| !c.is_control()).collect();
            let (name, value) = part.trim().split_once('=')?;
            let name = name.trim();
            if name.is_empty()
                || CLOUDFLARE_COOKIES
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(name))
            {
                return None;
            }
            Some((name.to_string(), value.trim().to_string()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_pairs_skip_cloudflare_and_junk() {
        let pairs = cookie_pairs(
            " sessionKey=sk-ant-sid01-abc==; lastActiveOrg=org-1;cf_clearance=x; __cf_bm=y;\r\n novalue; =empty; anthropic-device-id=d",
        );
        assert_eq!(
            pairs,
            vec![
                ("sessionKey".to_string(), "sk-ant-sid01-abc==".to_string()),
                ("lastActiveOrg".to_string(), "org-1".to_string()),
                ("anthropic-device-id".to_string(), "d".to_string()),
            ]
        );
    }

    #[test]
    fn probe_parsing() {
        let raw = serde_json::to_string(
            r#"{"origin":"https://claude.ai","ready":"complete","challenged":true}"#,
        )
        .unwrap();
        assert_eq!(
            parse_probe(&raw),
            Some(PageState {
                origin: "https://claude.ai".into(),
                ready: "complete".into(),
                challenged: true
            })
        );
        assert_eq!(parse_probe("null"), None);
        assert_eq!(parse_probe(""), None);
    }

    #[test]
    fn poll_parsing() {
        assert_eq!(parse_poll("\"pending\""), Poll::Pending);
        assert_eq!(parse_poll("\"gone\""), Poll::Gone);
        assert_eq!(parse_poll("null"), Poll::Pending);
        let failed = serde_json::to_string(r#"{"failed":true}"#).unwrap();
        assert_eq!(parse_poll(&failed), Poll::Done(Outcome::Failed));
        let ok = serde_json::to_string(
            r#"{"status":403,"contentType":"application/json","cfMitigated":"","body":"{\"type\":\"error\"}"}"#,
        )
        .unwrap();
        let Poll::Done(Outcome::Response {
            status,
            content_type,
            cf_mitigated,
            body,
        }) = parse_poll(&ok)
        else {
            panic!("expected a response");
        };
        assert_eq!(status, 403);
        // Same mapping as the HTTP path.
        assert_eq!(
            api::classify(status, &content_type, &cf_mitigated, body.as_bytes()),
            Err(ApiError::Unauthorized(403))
        );
    }

    #[test]
    fn fetch_script_escapes_url() {
        let js = fetch_script(7, "https://claude.ai/api/x?a=1&b=\"2\"");
        assert!(js.contains(r#"fetch("https://claude.ai/api/x?a=1&b=\"2\"", {"#));
        assert!(js.contains(r#"const id = "7";"#));
        assert!(js.contains(r#"credentials: "include""#));
    }
}
