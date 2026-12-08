//! The engine: owns the one `AppState` (plan §4), runs fetches, applies alert
//! rules, persists, and pushes every change to the UI (`state-changed`) and tray.
//!
//! Locking: `inner` is a std Mutex that is never held across an `.await` and
//! never held while calling `emit` (which locks it again).

use std::sync::{Arc, Mutex, MutexGuard};

use chrono::{DateTime, Utc};
use cub_core::alerts;
use cub_core::feed::{self, FeedState};
use cub_core::fmt;
use cub_core::history;
use cub_core::model::{Band, UsageSnapshot};
use cub_core::parse;
use cub_core::settings::{AccountRecord, Persisted, Settings, SettingsPatch};
use cub_core::state::{
    mask_cookie, AccountView, AppState, AuthStatus, CookieView, FetchView, HistoryPoint,
    SystemView, UiView, UpdateInstallView, STATE_EVENT,
};
use cub_core::status::{self, StatusSummary, Toast};
use log::{info, warn};
use tauri::{AppHandle, Emitter, Manager};

use crate::api::{self, ApiError, ClaudeClient};
use crate::system::{self, SystemLook};
use crate::tray_icon::IconState;
use crate::{autostart, flyout, hotkey, notify, secrets, store, tray, updater};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_ACCOUNT_ID: &str = "default";
/// Placeholder left in the feed URL until the fork exists; the feed is skipped while present.
const FEED_PLACEHOLDER: &str = "/OWNER/";

struct Inner {
    settings: Settings,
    persisted: Persisted,
    cookie: Option<String>,
    auth: AuthStatus,
    usage: Option<UsageSnapshot>,
    fetch: FetchView,
    status_summary: Option<StatusSummary>,
    status_last: Option<DateTime<Utc>>,
    status_fetched_this_run: bool,
    feed: FeedState,
    update_install: UpdateInstallView,
    look: SystemLook,
    system: SystemView,
    ui: UiView,
    history: Vec<HistoryPoint>,
    /// Last thing drawn in the tray, to skip identical redraws.
    tray_drawn: Option<(IconState, String, bool)>,
}

pub struct Engine {
    app: AppHandle,
    inner: Mutex<Inner>,
    /// Held for the duration of a usage fetch: at most one in flight.
    usage_fetch: tokio::sync::Mutex<()>,
    client: ClaudeClient,
}

impl Engine {
    /// Load settings, state, history and the active account's cookie.
    pub fn init(app: AppHandle) -> Arc<Engine> {
        let mut settings = store::load_settings();
        // Builds made before the fork existed saved the placeholder feed URL; once
        // the real default ships, pick it up instead of keeping the dead one.
        if settings.feed_url.contains(FEED_PLACEHOLDER) {
            settings.feed_url = cub_core::settings::DEFAULT_FEED_URL.to_string();
        }
        let mut persisted = store::load_persisted();
        let history = store::load_history();

        if persisted.active_account_id.is_none() {
            if let Some(first) = persisted.accounts.first() {
                persisted.active_account_id = Some(first.id.clone());
            }
        }
        let cookie = persisted
            .active_account_id
            .as_deref()
            .and_then(secrets::load_cookie)
            .filter(|c| !c.trim().is_empty());
        let auth = if cookie.is_some() {
            AuthStatus::Ok
        } else {
            AuthStatus::NoCookie
        };
        let ui = UiView {
            show_pin_tip: !persisted.pin_tip_dismissed,
            open_cookie_panel: cookie.is_none(),
            focus_section: if cookie.is_none() {
                Some("cookie".into())
            } else {
                None
            },
            focus_seq: 0,
        };

        let engine = Arc::new(Engine {
            client: ClaudeClient::new(app.clone()),
            app,
            usage_fetch: tokio::sync::Mutex::new(()),
            inner: Mutex::new(Inner {
                settings,
                persisted,
                cookie,
                auth,
                usage: None,
                fetch: FetchView::default(),
                status_summary: None,
                status_last: None,
                status_fetched_this_run: false,
                feed: FeedState::default(),
                update_install: UpdateInstallView::default(),
                look: SystemLook::default(),
                system: SystemView::default(),
                ui,
                history,
                tray_drawn: None,
            }),
        });
        info!(
            "engine ready (cookie present: {})",
            engine.lock().cookie.is_some()
        );
        engine
    }

    /// The engine managed by Tauri.
    pub fn get(app: &AppHandle) -> Arc<Engine> {
        app.state::<Arc<Engine>>().inner().clone()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    // ---------------------------------------------------------------- snapshot

    pub fn snapshot(&self) -> AppState {
        let g = self.lock();
        let tracked = tracked_ids(&g.settings);
        AppState {
            app_version: APP_VERSION.to_string(),
            cookie: CookieView {
                present: g.cookie.is_some(),
                masked: g.cookie.as_deref().map(mask_cookie),
            },
            auth: g.auth,
            usage: g.usage.clone(),
            fetch: g.fetch.clone(),
            status: status::build_view(g.status_summary.as_ref(), &tracked, g.status_last)
                .filter(|_| g.status_summary.is_some()),
            banner: feed::visible_banner(&g.feed, &g.persisted.feed),
            update_install: g.update_install.clone(),
            settings: g.settings.clone(),
            system: g.system.clone(),
            ui: g.ui.clone(),
            history: g.history.clone(),
            accounts: g
                .persisted
                .accounts
                .iter()
                .map(|a| AccountView {
                    id: a.id.clone(),
                    label: a.label.clone(),
                    active: g.persisted.active_account_id.as_deref() == Some(a.id.as_str()),
                })
                .collect(),
        }
    }

    /// Push the current state to the UI and redraw the tray if it changed.
    pub fn emit(&self) {
        let state = self.snapshot();
        if let Err(e) = self.app.emit_to(flyout::FLYOUT_LABEL, STATE_EVENT, &state) {
            warn!("emit failed: {e}");
        }
        self.update_tray(false);
    }

    /// Redraw tray icon + tooltip (also called every minute for the countdown).
    pub fn update_tray(&self, force: bool) {
        let (icon, tip, dark) = {
            let g = self.lock();
            let icon = icon_state(&g);
            let tip = fmt::tooltip(
                g.auth,
                g.usage.as_ref(),
                g.fetch.stale,
                g.fetch.last_success,
                Utc::now(),
            );
            (icon, tip, g.look.taskbar_dark)
        };
        {
            let mut g = self.lock();
            let next = (icon.clone(), tip.clone(), dark);
            if !force && g.tray_drawn.as_ref() == Some(&next) {
                return;
            }
            g.tray_drawn = Some(next);
        }
        tray::update(&self.app, &icon, &tip);
    }

    // ------------------------------------------------------------------ usage

    /// Fetch usage (+ resets, extra usage, free credits). No-op if one is in flight.
    pub async fn refresh_usage(&self) {
        let Ok(_guard) = self.usage_fetch.try_lock() else {
            return;
        };
        // A cookie saved while a fetch was in flight found it busy (no-op above);
        // fetch again with the new cookie rather than wait for the next tick.
        while self.fetch_usage_once().await {}
    }

    /// One usage fetch. Returns true when the cookie was replaced mid-fetch and
    /// the result was discarded, so the caller should fetch again.
    async fn fetch_usage_once(&self) -> bool {
        let cookie = {
            let mut g = self.lock();
            match g.cookie.clone() {
                None => {
                    g.fetch.error = Some("Session cookie not set".into());
                    g.fetch.loading = false;
                    None
                }
                Some(c) => {
                    g.fetch.loading = true;
                    Some(c)
                }
            }
        };
        self.emit();
        let Some(cookie) = cookie else { return false };

        let result = self.client.fetch_all(&cookie).await;
        let now = Utc::now();
        let mut toasts: Vec<(Toast, &'static str)> = Vec::new();
        {
            let mut g = self.lock();
            // The cookie may have been cleared or replaced while we were fetching.
            if g.cookie.as_deref() != Some(cookie.as_str()) {
                let has_new = g.cookie.is_some();
                g.fetch.loading = false;
                drop(g);
                self.emit();
                return has_new;
            }
            g.fetch.loading = false;
            match result.usage {
                Ok(json) => match parse::parse_usage(&json) {
                    Ok(data) => {
                        let mut snap = g.usage.clone().unwrap_or_default();
                        snap.usage = data;
                        snap.fetched_at = Some(now);
                        if snap.credit_currency.is_empty() {
                            snap.credit_currency = "USD".into();
                        }
                        if let Ok(v) = &result.limit_resets {
                            snap.limit_resets =
                                parse::parse_limit_resets(v.get("cedar_ember"), now);
                        }
                        if let Ok(v) = &result.prepaid {
                            let p = parse::parse_prepaid(v);
                            snap.free_credits_minor = p.amount_minor;
                            if let Some(c) = p.currency {
                                snap.credit_currency = c;
                            }
                        }
                        if let Ok(v) = &result.overage {
                            let o = parse::parse_overage(v);
                            snap.credit_currency = o.currency.clone();
                            snap.extra = Some(o);
                        }
                        let first_ever = !g.persisted.first_fetch_toast_shown;
                        g.usage = Some(snap);
                        g.auth = AuthStatus::Ok;
                        g.fetch.error = None;
                        g.fetch.stale = false;
                        g.fetch.consecutive_failures = 0;
                        g.fetch.last_success = Some(now);
                        g.fetch.info = match g.fetch.info.as_deref() {
                            Some(SAVED_FETCHING) => Some(COOKIE_WORKS.into()),
                            _ => None,
                        };
                        g.persisted.cookie_expired_notified = false;
                        if g.ui.open_cookie_panel && g.ui.focus_section.as_deref() == Some("cookie")
                        {
                            g.ui.open_cookie_panel = false;
                        }

                        toasts.extend(
                            self.collect_usage_alerts(&mut g)
                                .into_iter()
                                .map(|t| (t, "usage")),
                        );
                        if first_ever {
                            let h = g.usage.as_ref().map(|s| s.usage.headline());
                            if let Some(h) = h {
                                toasts
                                    .push((alerts::first_fetch_toast(h.percent, h.kind), "usage"));
                            }
                            g.persisted.first_fetch_toast_shown = true;
                        }
                        let usage = g.usage.as_ref().map(|s| s.usage.clone());
                        if let Some(u) = usage {
                            history::record(&mut g.history, &u, now);
                            let _ = store::save_history(&g.history);
                        }
                        let _ = store::save_persisted(&g.persisted);
                    }
                    Err(_) => self.note_failure(&mut g, "Invalid response from claude.ai"),
                },
                Err(ApiError::Unauthorized(code)) => {
                    info!("usage fetch unauthorized ({code})");
                    g.auth = AuthStatus::Expired;
                    g.fetch.error = Some("Cookie expired — paste a new one".into());
                    g.fetch.info = None;
                    g.fetch.stale = g.usage.is_some();
                    g.ui.open_cookie_panel = true;
                    if !g.persisted.cookie_expired_notified {
                        g.persisted.cookie_expired_notified = true;
                        let _ = store::save_persisted(&g.persisted);
                        toasts.push((alerts::cookie_expired_toast(), "cookie"));
                    }
                }
                Err(ApiError::Network(e)) => {
                    info!("usage fetch network error: {}", crate::logging::redact(&e));
                    self.note_failure(&mut g, "Network error");
                }
                Err(ApiError::Http(code)) => self.note_failure(&mut g, &format!("HTTP {code}")),
                Err(ApiError::Challenge) => {
                    self.note_failure(&mut g, "claude.ai blocked the request (Cloudflare check)")
                }
                Err(ApiError::Parse) => {
                    self.note_failure(&mut g, "Invalid response from claude.ai")
                }
            }
        }
        self.emit();
        for (t, section) in toasts {
            notify::show(&self.app, &t, Some(section));
        }
        false
    }

    fn note_failure(&self, g: &mut Inner, message: &str) {
        g.fetch.error = Some(message.to_string());
        g.fetch.info = None;
        g.fetch.stale = g.usage.is_some();
        g.fetch.consecutive_failures = g.fetch.consecutive_failures.saturating_add(1);
    }

    /// Headline threshold alerts (exact macOS port) plus E3 per-limit alerts.
    fn collect_usage_alerts(&self, g: &mut Inner) -> Vec<Toast> {
        let Some(snap) = g.usage.clone() else {
            return vec![];
        };
        let mut out = Vec::new();
        let headline = snap.usage.headline();
        let thresholds = g.settings.alert_thresholds.clone();
        let crossed = alerts::check_thresholds(
            headline.percent,
            g.settings.usage_alerts,
            &mut g.persisted.last_notified_threshold,
            &thresholds,
        );
        out.extend(
            crossed
                .iter()
                .map(|_| alerts::usage_toast(headline.percent, headline.kind)),
        );

        if g.settings.per_limit_alerts {
            let enabled = g.settings.usage_alerts;
            let mut per = |key: &str, name: &str, pct: Option<i64>| {
                let Some(pct) = pct else { return };
                let last = g
                    .persisted
                    .per_limit_last_threshold
                    .entry(key.to_string())
                    .or_insert(0);
                let crossed = alerts::check_thresholds(pct, enabled, last, &thresholds);
                out.extend(crossed.iter().map(|_| alerts::per_limit_toast(pct, name)));
            };
            per(
                "sonnet",
                "weekly Sonnet",
                snap.usage.weekly_sonnet.as_ref().map(|l| l.utilization),
            );
            per(
                "fable",
                "weekly Fable",
                snap.usage.weekly_fable.as_ref().map(|l| l.utilization),
            );
            let extra_pct = snap
                .extra
                .as_ref()
                .filter(|e| e.limit_minor > 0 && e.spent_minor > 0)
                .map(|e| ((e.spent_minor as f64 / e.limit_minor as f64) * 100.0).round() as i64);
            per("extra", "extra usage", extra_pct);
        }
        out
    }

    // ----------------------------------------------------------------- status

    pub async fn refresh_status(&self) {
        let json = match api::get_public_json(status::SUMMARY_URL).await {
            Ok(j) => j,
            Err(e) => {
                info!("status fetch failed: {e:?}");
                return;
            }
        };
        let Some(summary) = status::parse_summary(&json) else {
            warn!("status summary missing indicator/description");
            return;
        };
        let toast = {
            let mut g = self.lock();
            let is_first = !g.status_fetched_this_run;
            if !summary.components.is_empty() && g.settings.tracked_component_ids.is_none() {
                g.settings.tracked_component_ids =
                    Some(status::seed_tracked_ids(&summary.components));
                let _ = store::save_settings(&g.settings);
            }
            let tracked = tracked_ids(&g.settings);
            let components = if summary.components.is_empty() {
                status::default_components()
            } else {
                summary.components.clone()
            };
            let effective = status::effective_indicator(&components, &tracked);
            let toast = status::transition_toast(
                is_first,
                g.persisted.last_effective_indicator.as_deref(),
                &effective,
                &summary.description,
                g.settings.status_alerts,
            );
            g.persisted.last_effective_indicator = Some(effective);
            let _ = store::save_persisted(&g.persisted);
            g.status_summary = Some(summary);
            g.status_last = Some(Utc::now());
            g.status_fetched_this_run = true;
            toast
        };
        self.emit();
        if let Some(t) = toast {
            notify::show(&self.app, &t, Some("status"));
        }
    }

    pub fn toggle_component(&self, id: &str) {
        {
            let mut g = self.lock();
            let mut ids = tracked_ids(&g.settings);
            if let Some(pos) = ids.iter().position(|x| x == id) {
                ids.remove(pos);
            } else {
                ids.push(id.to_string());
            }
            g.settings.tracked_component_ids = Some(ids);
            let _ = store::save_settings(&g.settings);
        }
        self.emit();
    }

    // ------------------------------------------------------------------- feed

    pub async fn refresh_feed(&self) {
        let url = self.lock().settings.feed_url.clone();
        if !url.contains(FEED_PLACEHOLDER) && feed::is_safe_url(&url) {
            match api::get_public_json(&url).await {
                Ok(json) => {
                    let parsed = feed::parse_feed(&json);
                    let toasts = {
                        let mut g = self.lock();
                        let now = Utc::now().timestamp_millis() as f64 / 1000.0;
                        let Inner {
                            persisted,
                            feed: state,
                            ..
                        } = &mut *g;
                        let t =
                            feed::apply_feed(&parsed, APP_VERSION, &mut persisted.feed, state, now);
                        let _ = store::save_persisted(&g.persisted);
                        t
                    };
                    self.emit();
                    for t in toasts {
                        notify::show(&self.app, &t, Some("banner"));
                    }
                }
                Err(e) => info!("feed fetch failed: {e:?}"),
            }
        }
        let can_install = updater::check(&self.app).await;
        {
            let mut g = self.lock();
            g.update_install.can_install = can_install;
        }
        self.emit();
    }

    pub fn dismiss_banner(&self) {
        {
            let mut g = self.lock();
            let Inner {
                persisted,
                feed: state,
                ..
            } = &mut *g;
            feed::dismiss_current(state, &mut persisted.feed);
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
    }

    pub fn set_update_install(&self, f: impl FnOnce(&mut UpdateInstallView)) {
        {
            let mut g = self.lock();
            f(&mut g.update_install);
        }
        self.emit();
    }

    // ------------------------------------------------------------ all / misc

    /// Usage + status + feed, concurrently, in the background.
    pub fn refresh_all(self: &Arc<Self>) {
        let (a, b, c) = (self.clone(), self.clone(), self.clone());
        tauri::async_runtime::spawn(async move { a.refresh_usage().await });
        tauri::async_runtime::spawn(async move { b.refresh_status().await });
        tauri::async_runtime::spawn(async move { c.refresh_feed().await });
    }

    /// Usage + status (the 5-minute poll).
    pub fn refresh_usage_and_status(self: &Arc<Self>) {
        let (a, b) = (self.clone(), self.clone());
        tauri::async_runtime::spawn(async move { a.refresh_usage().await });
        tauri::async_runtime::spawn(async move { b.refresh_status().await });
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.lock().fetch.consecutive_failures
    }

    pub fn is_stale_or_failing(&self) -> bool {
        let g = self.lock();
        g.fetch.consecutive_failures > 0 && g.auth != AuthStatus::Expired
    }

    /// Ask the UI to scroll to / expand a section.
    pub fn request_focus(&self, section: &str) {
        {
            let mut g = self.lock();
            g.ui.focus_section = Some(section.to_string());
            g.ui.focus_seq += 1;
            if section == "cookie" {
                g.ui.open_cookie_panel = true;
            }
        }
        self.emit();
    }

    pub fn dismiss_pin_tip(&self) {
        {
            let mut g = self.lock();
            g.persisted.pin_tip_dismissed = true;
            g.ui.show_pin_tip = false;
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
    }

    pub fn test_notification(&self) {
        notify::show(&self.app, &alerts::test_toast(), Some("usage"));
    }

    // ----------------------------------------------------------------- cookie

    pub fn save_cookie(self: &Arc<Self>, raw: &str) -> Result<(), String> {
        let cookie = raw.trim().to_string();
        if cookie.is_empty() {
            self.lock().fetch.error = Some("Cookie field is empty!".into());
            self.emit();
            return Ok(());
        }
        {
            let mut g = self.lock();
            if g.persisted.active_account_id.is_none() {
                if g.persisted.accounts.is_empty() {
                    g.persisted.accounts.push(AccountRecord {
                        id: DEFAULT_ACCOUNT_ID.into(),
                        label: "Account 1".into(),
                    });
                }
                g.persisted.active_account_id = Some(g.persisted.accounts[0].id.clone());
            }
            let id = g.persisted.active_account_id.clone().unwrap_or_default();
            secrets::save_cookie(&id, &cookie)?;
            g.cookie = Some(cookie);
            g.auth = AuthStatus::Ok;
            g.fetch.error = None;
            g.fetch.info = Some(SAVED_FETCHING.into());
            g.persisted.cookie_expired_notified = false;
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.refresh_usage().await });
        Ok(())
    }

    /// macOS `clearSessionCookie`: forget the cookie and reset all usage data.
    pub fn clear_cookie(&self) -> Result<(), String> {
        {
            let mut g = self.lock();
            if let Some(id) = g.persisted.active_account_id.clone() {
                secrets::clear_cookie(&id)?;
            }
            reset_account_data(&mut g);
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
        Ok(())
    }

    // --------------------------------------------------------------- settings

    pub fn set_settings(&self, patch: SettingsPatch) -> Result<(), String> {
        let mut result = Ok(());
        if let Some(on) = patch.start_with_windows {
            result = autostart::set(&self.app, on);
        }
        let (hotkey_changed, appearance_changed, enabled, accel) = {
            let mut g = self.lock();
            let before = g.settings.clone();
            g.settings.apply(&patch);
            store::save_settings(&g.settings)?;
            (
                before.shortcut_enabled != g.settings.shortcut_enabled
                    || before.shortcut != g.settings.shortcut,
                before.appearance != g.settings.appearance,
                g.settings.shortcut_enabled,
                g.settings.shortcut.clone(),
            )
        };
        if hotkey_changed {
            self.apply_hotkey(enabled, &accel);
        }
        if appearance_changed || patch.start_with_windows.is_some() {
            self.refresh_system();
        }
        self.emit();
        result
    }

    /// Register the hotkey and record the outcome for the UI.
    pub fn apply_hotkey(&self, enabled: bool, accel: &str) {
        let res = hotkey::apply(&self.app, enabled, accel);
        let mut g = self.lock();
        match res {
            Ok(registered) => {
                g.system.hotkey_registered = registered;
                g.system.hotkey_error = None;
            }
            Err(msg) => {
                g.system.hotkey_registered = false;
                g.system.hotkey_error = Some(msg);
            }
        }
    }

    /// Re-read theme/high-contrast/autostart from the OS and restyle the flyout.
    pub fn refresh_system(&self) {
        let look = system::detect();
        let autostart = autostart::is_enabled(&self.app);
        let dark = {
            let mut g = self.lock();
            let dark = system::resolve_dark(g.settings.appearance, &look);
            g.look = look;
            g.system.autostart = autostart;
            g.system.dark = dark;
            g.system.high_contrast = look.high_contrast;
            g.system.win11 = look.win11;
            dark
        };
        if let Some(w) = self.app.get_webview_window(flyout::FLYOUT_LABEL) {
            system::apply_window_look(&w, dark, &look);
        }
        self.emit();
    }

    // --------------------------------------------------------------- accounts

    /// E6: add a blank account, make it active and open the cookie panel.
    pub fn add_account(&self) {
        {
            let mut g = self.lock();
            let n = g.persisted.accounts.len() + 1;
            let id = uuid::Uuid::new_v4().to_string();
            g.persisted.accounts.push(AccountRecord {
                id: id.clone(),
                label: format!("Account {n}"),
            });
            g.persisted.active_account_id = Some(id);
            reset_account_data(&mut g);
            g.ui.open_cookie_panel = true;
            g.ui.focus_section = Some("cookie".into());
            g.ui.focus_seq += 1;
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
    }

    /// E6: switch the active account and refetch.
    pub fn switch_account(self: &Arc<Self>, id: &str) -> Result<(), String> {
        {
            let mut g = self.lock();
            if !g.persisted.accounts.iter().any(|a| a.id == id) {
                return Err("Unknown account".into());
            }
            g.persisted.active_account_id = Some(id.to_string());
            reset_account_data(&mut g);
            g.cookie = secrets::load_cookie(id).filter(|c| !c.trim().is_empty());
            g.auth = if g.cookie.is_some() {
                AuthStatus::Ok
            } else {
                AuthStatus::NoCookie
            };
            g.ui.open_cookie_panel = g.cookie.is_none();
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
        let me = self.clone();
        tauri::async_runtime::spawn(async move { me.refresh_usage().await });
        Ok(())
    }

    /// E6: remove an account and its stored cookie.
    pub fn remove_account(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let next = {
            let mut g = self.lock();
            secrets::clear_cookie(id)?;
            g.persisted.accounts.retain(|a| a.id != id);
            let was_active = g.persisted.active_account_id.as_deref() == Some(id);
            let _ = store::save_persisted(&g.persisted);
            if was_active {
                g.persisted.active_account_id = None;
                reset_account_data(&mut g);
                g.persisted.accounts.first().map(|a| a.id.clone())
            } else {
                None
            }
        };
        match next {
            Some(n) => self.switch_account(&n),
            None => {
                self.emit();
                Ok(())
            }
        }
    }

    pub fn rename_account(&self, id: &str, label: &str) -> Result<(), String> {
        {
            let mut g = self.lock();
            let label = label.trim();
            if label.is_empty() {
                return Err("Name can't be empty".into());
            }
            let acc = g
                .persisted
                .accounts
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or("Unknown account")?;
            acc.label = label.chars().take(40).collect();
            let _ = store::save_persisted(&g.persisted);
        }
        self.emit();
        Ok(())
    }

    /// E1: a cookie captured by in-app sign-in.
    pub fn cookie_captured(self: &Arc<Self>, cookie: &str) -> Result<(), String> {
        self.save_cookie(cookie)
    }
}

const SAVED_FETCHING: &str = "Cookie saved, fetching...";
const COOKIE_WORKS: &str = "Cookie works — usage loaded";

fn tracked_ids(settings: &Settings) -> Vec<String> {
    settings
        .tracked_component_ids
        .clone()
        .unwrap_or_else(status::default_tracked_ids)
}

/// Everything `clearSessionCookie` resets on macOS.
fn reset_account_data(g: &mut Inner) {
    g.cookie = None;
    g.auth = AuthStatus::NoCookie;
    g.usage = None;
    g.fetch = FetchView::default();
    g.persisted.last_notified_threshold = 0;
    g.persisted.per_limit_last_threshold.clear();
    g.persisted.cookie_expired_notified = false;
    g.history.clear();
    let _ = store::save_history(&g.history);
}

fn icon_state(g: &Inner) -> IconState {
    if g.cookie.is_none() {
        return IconState::NoCookie;
    }
    if g.auth == AuthStatus::Expired {
        return IconState::Expired;
    }
    match &g.usage {
        Some(snap) => {
            let h = snap.usage.headline();
            IconState::Percent {
                percent: h.percent,
                band: Band::for_percent(h.percent),
                stale: g.fetch.stale,
            }
        }
        None => IconState::NoCookie,
    }
}
