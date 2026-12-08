//! The flyout window (plan §6, §7.1): borderless, 360 px wide (DPI-scaled), height
//! follows content up to 600 px, anchored to the tray icon on any taskbar edge and
//! monitor, never off-screen; hides on focus loss and Esc.
//!
//! FROZEN CONTRACT (wave 0): signatures below.
//!
//! Open/close animation: `show` emits `flyout-shown` (payload: the taskbar edge,
//! "bottom" | "top" | "left" | "right") so the UI can slide its content in from
//! that side; `hide` emits `flyout-hiding`, lets the UI fade out for
//! `HIDE_DELAY`, then hides the window. A `show` during that delay cancels the
//! pending hide (generation counter), and a hiding window counts as not visible.
//!
//! State (last anchor, logical content height, instant of the last focus-loss
//! hide, last taskbar edge, pending-hide generation) lives in a module-private `OnceLock<Mutex<_>>`. The lock is never held
//! across a window call: window operations can synchronously dispatch window
//! events (e.g. `Focused(false)`) whose handler locks the state again.

use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use tauri::{
    AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::engine::Engine;

pub const FLYOUT_LABEL: &str = "flyout";
/// Logical (CSS px) width.
pub const WIDTH: f64 = 360.0;
/// Logical max height; content scrolls past this.
pub const MAX_HEIGHT: f64 = 600.0;
pub const MIN_HEIGHT: f64 = 100.0;

/// Logical height before the UI has reported its content height.
const INITIAL_HEIGHT: f64 = 400.0;
/// Logical gap between the flyout and the taskbar / work-area edges.
const GAP: f64 = 8.0;
/// A tray click that lands this soon after a focus-loss hide is the same click
/// that caused the focus loss (clicking the tray icon deactivates the flyout
/// before the tray event arrives), so `toggle` must not reopen the window.
const REOPEN_GUARD: Duration = Duration::from_millis(300);
/// How long the UI gets to play its close animation before the window hides.
/// Matches the exit transition in App.svelte (plus a frame of slack).
const HIDE_DELAY: Duration = Duration::from_millis(130);

/// UI events for the open/close animation.
pub const SHOWN_EVENT: &str = "flyout-shown";
pub const HIDING_EVENT: &str = "flyout-hiding";

/// A physical-pixel rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PxRect {
    fn right(&self) -> i64 {
        self.x as i64 + self.width as i64
    }
    fn bottom(&self) -> i64 {
        self.y as i64 + self.height as i64
    }
    fn center(&self) -> (i64, i64) {
        (
            self.x as i64 + self.width as i64 / 2,
            self.y as i64 + self.height as i64 / 2,
        )
    }
    fn contains(&self, (px, py): (i64, i64)) -> bool {
        px >= self.x as i64 && px < self.right() && py >= self.y as i64 && py < self.bottom()
    }
    /// Squared distance from a point to the rect (0 when inside).
    fn dist2(&self, (px, py): (i64, i64)) -> i64 {
        let dx = if px < self.x as i64 {
            self.x as i64 - px
        } else if px >= self.right() {
            px - self.right() + 1
        } else {
            0
        };
        let dy = if py < self.y as i64 {
            self.y as i64 - py
        } else if py >= self.bottom() {
            py - self.bottom() + 1
        } else {
            0
        };
        dx * dx + dy * dy
    }
}

/// Which monitor edge the taskbar sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    fn as_str(self) -> &'static str {
        match self {
            Edge::Bottom => "bottom",
            Edge::Top => "top",
            Edge::Left => "left",
            Edge::Right => "right",
        }
    }
}

struct State {
    anchor: Option<PxRect>,
    /// Logical (CSS px) height, already clamped to MIN..=MAX.
    height: f64,
    last_blur_hide: Option<Instant>,
    /// Taskbar edge used by the last placement (drives the slide direction).
    edge: Edge,
    /// True between `hide` and the delayed `win.hide()`.
    hiding: bool,
    /// Bumped by every `hide` and `show`; a delayed hide only runs if unchanged.
    hide_gen: u64,
}

fn state() -> MutexGuard<'static, State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE
        .get_or_init(|| {
            Mutex::new(State {
                anchor: None,
                height: INITIAL_HEIGHT,
                last_blur_hide: None,
                edge: Edge::Bottom,
                hiding: false,
                hide_gen: 0,
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(FLYOUT_LABEL)
}

/// Create the hidden flyout window (call once in setup).
///
/// The window is transparent so `system.rs` can put Mica behind the webview; on
/// Windows 11 DWM rounds its corners (a no-op on Windows 10). Closing (Alt+F4)
/// only hides it. Losing focus hides it and records the instant for `toggle`.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let win = WebviewWindowBuilder::new(app, FLYOUT_LABEL, WebviewUrl::App("index.html".into()))
        .title("ClaudeUsageBar")
        .inner_size(WIDTH, INITIAL_HEIGHT)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(true)
        .visible(false)
        .build()?;

    round_corners(&win);

    let handle = app.clone();
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(&handle);
        }
        // Only a blur of a *visible* flyout counts as click-away: `hide()` itself
        // also produces `Focused(false)`, and recording that would make the next
        // hotkey/tray toggle within the guard window a no-op.
        WindowEvent::Focused(false) if is_visible(&handle) => {
            hide(&handle);
            state().last_blur_hide = Some(Instant::now());
        }
        _ => {}
    });
    Ok(())
}

/// Ask DWM for Windows 11 rounded corners. Windows 10 rejects the attribute;
/// that error is ignored on purpose.
#[cfg(windows)]
fn round_corners(win: &WebviewWindow) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    let Ok(hwnd) = win.hwnd() else { return };
    let pref = DWMWCP_ROUND;
    // SAFETY: valid HWND owned by this process; the pointer/size describe a
    // live DWM_WINDOW_CORNER_PREFERENCE (an i32) for the duration of the call.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&pref) as u32,
        )
    };
}

#[cfg(not(windows))]
fn round_corners(_win: &WebviewWindow) {}

/// Show and focus, anchored to `anchor` (tray icon rect) or the last known anchor,
/// or the primary monitor's notification-area corner.
///
/// A given anchor is remembered for later anchor-less opens (hotkey, second
/// launch). After showing, the engine re-reads theme/autostart so the flyout is
/// fresh on every open.
pub fn show(app: &AppHandle, anchor: Option<PxRect>) {
    if let Some(a) = anchor {
        state().anchor = Some(a);
    }
    let Some(win) = window(app) else {
        log::warn!("flyout::show before flyout::create");
        return;
    };
    {
        // Cancel a pending animated hide.
        let mut s = state();
        s.hide_gen = s.hide_gen.wrapping_add(1);
        s.hiding = false;
    }
    place(app, &win);
    let edge = state().edge.as_str();
    if let Err(e) = win.show() {
        log::warn!("flyout show failed: {e}");
    }
    let _ = win.set_focus();
    let _ = app.emit_to(FLYOUT_LABEL, SHOWN_EVENT, edge);
    Engine::get(app).refresh_system();
}

/// Animated hide: tell the UI to play its close transition, then hide the window
/// after `HIDE_DELAY` unless a `show` (or another hide) came in meanwhile.
pub fn hide(app: &AppHandle) {
    let Some(win) = window(app) else { return };
    if !win.is_visible().unwrap_or(false) {
        return;
    }
    let gen = {
        let mut s = state();
        if s.hiding {
            return;
        }
        s.hiding = true;
        s.hide_gen = s.hide_gen.wrapping_add(1);
        s.hide_gen
    };
    let _ = app.emit_to(FLYOUT_LABEL, HIDING_EVENT, ());
    std::thread::spawn(move || {
        std::thread::sleep(HIDE_DELAY);
        let still_hiding = {
            let mut s = state();
            let ok = s.hiding && s.hide_gen == gen;
            if ok {
                s.hiding = false;
            }
            ok
        };
        if still_hiding {
            let _ = win.hide();
        }
    });
}

/// Toggle. A click on the tray icon that arrives right after a focus-loss hide
/// must not reopen it.
///
/// While the flyout is open, clicking its tray icon first deactivates the flyout
/// (focus-loss hide), then delivers the tray click; without the guard that click
/// would immediately reopen it.
pub fn toggle(app: &AppHandle, anchor: Option<PxRect>) {
    if is_visible(app) {
        hide(app);
        return;
    }
    let recent_blur = {
        let mut s = state();
        let recent = s.last_blur_hide.is_some_and(|t| t.elapsed() < REOPEN_GUARD);
        s.last_blur_hide = None;
        recent
    };
    if !recent_blur {
        show(app, anchor);
    }
}

/// Visible and not on its way out (a window mid-close-animation counts as hidden,
/// so a hotkey press during the fade reopens it rather than hiding it twice).
pub fn is_visible(app: &AppHandle) -> bool {
    window(app)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
        && !state().hiding
}

/// UI reports its content height (CSS px); clamp to MIN..=MAX and re-anchor.
///
/// Re-anchoring while visible keeps the edge next to the taskbar fixed (e.g. a
/// bottom taskbar keeps the window's bottom just above it as content grows).
/// Non-finite input is ignored.
pub fn set_content_height(app: &AppHandle, css_px: f64) {
    if !css_px.is_finite() {
        return;
    }
    state().height = css_px.clamp(MIN_HEIGHT, MAX_HEIGHT);
    if let Some(win) = window(app) {
        place(app, &win);
    }
}

/// Size and position the window for the current anchor and content height.
fn place(app: &AppHandle, win: &WebviewWindow) {
    let (stored_anchor, height) = {
        let s = state();
        (s.anchor, s.height)
    };
    let monitors = app.available_monitors().unwrap_or_default();
    let primary = app.primary_monitor().ok().flatten();

    let anchor_monitor = stored_anchor.and_then(|a| pick_monitor(&monitors, a));
    let (monitor, anchor) = match (anchor_monitor, stored_anchor) {
        (Some(m), Some(a)) => (m, a),
        _ => {
            let Some(m) = primary.or_else(|| monitors.first().cloned()) else {
                log::warn!("flyout: no monitors reported; leaving window where it is");
                return;
            };
            let a = synth_anchor(monitor_rect(&m), work_area_rect(&m));
            (m, a)
        }
    };
    let mon = monitor_rect(&monitor);
    let wa = work_area_rect(&monitor);
    let scale = monitor.scale_factor();
    let size = fit_size(height, scale, wa);
    let pos = compute_position(mon, wa, anchor, size, scale);
    state().edge = taskbar_edge(mon, wa, anchor);

    // Position first so a cross-monitor move (and its DPI-change resize by the
    // windowing layer) happens before the final size is applied; then position
    // again in case that resize nudged the window.
    let _ = win.set_position(pos);
    let _ = win.set_size(size);
    let _ = win.set_position(pos);
}

fn monitor_rect(m: &Monitor) -> PxRect {
    PxRect {
        x: m.position().x,
        y: m.position().y,
        width: m.size().width,
        height: m.size().height,
    }
}

fn work_area_rect(m: &Monitor) -> PxRect {
    let wa = m.work_area();
    PxRect {
        x: wa.position.x,
        y: wa.position.y,
        width: wa.size.width,
        height: wa.size.height,
    }
}

/// The monitor containing the anchor's centre, else the nearest one.
fn pick_monitor(monitors: &[Monitor], anchor: PxRect) -> Option<Monitor> {
    let rects: Vec<PxRect> = monitors.iter().map(monitor_rect).collect();
    pick_rect(&rects, anchor).map(|i| monitors[i].clone())
}

/// Index of the rect containing the anchor's centre, else the nearest one.
fn pick_rect(rects: &[PxRect], anchor: PxRect) -> Option<usize> {
    let c = anchor.center();
    rects
        .iter()
        .position(|r| r.contains(c))
        .or_else(|| (0..rects.len()).min_by_key(|&i| rects[i].dist2(c)))
}

/// Physical window size: fixed logical width, logical `height`, scaled; height
/// capped so the window plus both gaps fits the work area (content scrolls).
fn fit_size(height: f64, scale: f64, work_area: PxRect) -> PhysicalSize<u32> {
    let gap = gap_px(scale) as u32;
    let max_h = work_area.height.saturating_sub(2 * gap).max(1);
    let h = ((height * scale).round() as u32).clamp(1, max_h);
    let w = ((WIDTH * scale).round() as u32).max(1);
    PhysicalSize::new(w, h)
}

fn gap_px(scale: f64) -> i64 {
    (GAP * scale).round() as i64
}

/// A 1×1 anchor at the notification-area corner implied by the work area: the
/// far (right) end of a horizontal taskbar, the bottom end of a vertical one.
/// With no taskbar inset (auto-hide) it falls in the bottom-right corner.
fn synth_anchor(monitor: PxRect, work_area: PxRect) -> PxRect {
    let right = (monitor.right() - 1) as i32;
    let bottom = (monitor.bottom() - 1) as i32;
    let (x, y) = match inset_edge(monitor, work_area) {
        Some(Edge::Top) => (right, monitor.y),
        Some(Edge::Left) => (monitor.x, bottom),
        _ => (right, bottom),
    };
    PxRect {
        x,
        y,
        width: 1,
        height: 1,
    }
}

/// The edge where the work area is inset from the monitor (largest inset wins).
fn inset_edge(monitor: PxRect, wa: PxRect) -> Option<Edge> {
    let insets = [
        (Edge::Bottom, monitor.bottom() - wa.bottom()),
        (Edge::Top, wa.y as i64 - monitor.y as i64),
        (Edge::Left, wa.x as i64 - monitor.x as i64),
        (Edge::Right, monitor.right() - wa.right()),
    ];
    insets
        .iter()
        .filter(|(_, d)| *d > 0)
        // max_by_key returns the last max; iterate reversed so ties keep the
        // order above (Bottom first).
        .rev()
        .max_by_key(|(_, d)| *d)
        .map(|(e, _)| *e)
}

/// Taskbar edge: the inset side, else (auto-hide) the monitor edge nearest the
/// anchor's centre, ties preferring Bottom, Top, Left, Right.
fn taskbar_edge(monitor: PxRect, wa: PxRect, anchor: PxRect) -> Edge {
    if let Some(e) = inset_edge(monitor, wa) {
        return e;
    }
    let (cx, cy) = anchor.center();
    let dists = [
        (Edge::Bottom, monitor.bottom() - cy),
        (Edge::Top, cy - monitor.y as i64),
        (Edge::Left, cx - monitor.x as i64),
        (Edge::Right, monitor.right() - cx),
    ];
    // min_by_key returns the first minimum, so ties keep the order above.
    dists
        .iter()
        .min_by_key(|(_, d)| *d)
        .map(|(e, _)| *e)
        .unwrap_or(Edge::Bottom)
}

/// Clamp `v` into `[lo, hi]`, preferring `lo` when the range is empty (the
/// window is larger than the space: keep its top/left edge visible).
fn clamp_lo(v: i64, lo: i64, hi: i64) -> i64 {
    v.min(hi).max(lo)
}

/// Pure placement: given the monitor's full rect and work area (physical px), the
/// anchor rect and the window size, return the top-left so the window sits next to
/// the anchor on the taskbar's edge (bottom/top/left/right, inferred from where the
/// work area is inset) and is clamped fully inside the work area. 8 logical px gap.
///
/// With no inset (auto-hide taskbar) the edge is the monitor edge nearest the
/// anchor. Along the taskbar the window is centred on the anchor; across it, it
/// sits `gap` inside the work area. A window larger than the work area pins its
/// top/left edge to the work area (plus gap).
pub fn compute_position(
    monitor: PxRect,
    work_area: PxRect,
    anchor: PxRect,
    size: PhysicalSize<u32>,
    scale: f64,
) -> PhysicalPosition<i32> {
    let gap = gap_px(scale);
    let (w, h) = (size.width as i64, size.height as i64);
    let wa = work_area;
    let (ax, ay) = anchor.center();

    let (x, y) = match taskbar_edge(monitor, wa, anchor) {
        Edge::Bottom => (ax - w / 2, wa.bottom() - gap - h),
        Edge::Top => (ax - w / 2, wa.y as i64 + gap),
        Edge::Left => (wa.x as i64 + gap, ay - h / 2),
        Edge::Right => (wa.right() - gap - w, ay - h / 2),
    };
    let x = clamp_lo(x, wa.x as i64 + gap, wa.right() - gap - w);
    let y = clamp_lo(y, wa.y as i64 + gap, wa.bottom() - gap - h);
    PhysicalPosition::new(x as i32, y as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, width: u32, height: u32) -> PxRect {
        PxRect {
            x,
            y,
            width,
            height,
        }
    }
    fn sz(w: u32, h: u32) -> PhysicalSize<u32> {
        PhysicalSize::new(w, h)
    }
    fn pos(x: i32, y: i32) -> PhysicalPosition<i32> {
        PhysicalPosition::new(x, y)
    }
    /// The window lies fully inside the work area with the gap respected.
    fn assert_inside(p: PhysicalPosition<i32>, s: PhysicalSize<u32>, wa: PxRect, gap: i64) {
        assert!(p.x as i64 >= wa.x as i64 + gap, "left {p:?} {wa:?}");
        assert!(p.y as i64 >= wa.y as i64 + gap, "top {p:?} {wa:?}");
        assert!(
            p.x as i64 + s.width as i64 <= wa.right() - gap,
            "right {p:?} {wa:?}"
        );
        assert!(
            p.y as i64 + s.height as i64 <= wa.bottom() - gap,
            "bottom {p:?} {wa:?}"
        );
    }

    const MON: PxRect = PxRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn bottom_taskbar_100() {
        let wa = r(0, 0, 1920, 1032);
        let anchor = r(1500, 1040, 24, 32);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, anchor, s, 1.0);
        // centred on anchor x (1512), bottom 8px above the work area bottom.
        assert_eq!(p, pos(1512 - 180, 1032 - 8 - 400));
        assert_inside(p, s, wa, 8);
    }

    #[test]
    fn top_taskbar() {
        let wa = r(0, 48, 1920, 1032);
        let anchor = r(1500, 8, 24, 32);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, anchor, s, 1.0);
        assert_eq!(p, pos(1512 - 180, 48 + 8));
    }

    #[test]
    fn left_taskbar() {
        let wa = r(62, 0, 1858, 1080);
        let anchor = r(20, 500, 24, 24);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, anchor, s, 1.0);
        assert_eq!(p, pos(62 + 8, 512 - 200));
    }

    #[test]
    fn right_taskbar() {
        let wa = r(0, 0, 1858, 1080);
        let anchor = r(1880, 500, 24, 24);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, anchor, s, 1.0);
        assert_eq!(p, pos(1858 - 8 - 360, 512 - 200));
    }

    #[test]
    fn anchor_near_corner_is_clamped() {
        // Bottom taskbar, tray icon at the far right: window can't centre on it.
        let wa = r(0, 0, 1920, 1032);
        let anchor = r(1900, 1040, 16, 32);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, anchor, s, 1.0);
        assert_eq!(p, pos(1920 - 8 - 360, 1032 - 8 - 400));
        // Vertical taskbar, icon at the very bottom.
        let wa = r(0, 0, 1858, 1080);
        let p = compute_position(MON, wa, r(1880, 1070, 24, 10), s, 1.0);
        assert_eq!(p, pos(1858 - 8 - 360, 1080 - 8 - 400));
        // Top-left corner.
        let wa = r(62, 0, 1858, 1080);
        let p = compute_position(MON, wa, r(0, 0, 24, 24), s, 1.0);
        assert_eq!(p, pos(70, 8));
    }

    #[test]
    fn scale_150_and_200() {
        // 2560x1440 @150%: 72px taskbar, gap 12, window 540x600.
        let mon = r(0, 0, 2560, 1440);
        let wa = r(0, 0, 2560, 1368);
        let s = fit_size(400.0, 1.5, wa);
        assert_eq!(s, sz(540, 600));
        let p = compute_position(mon, wa, r(2000, 1380, 36, 48), s, 1.5);
        assert_eq!(p, pos(2018 - 270, 1368 - 12 - 600));
        assert_inside(p, s, wa, 12);

        // 3840x2160 @200%: 96px taskbar, gap 16, window 720x800.
        let mon = r(0, 0, 3840, 2160);
        let wa = r(0, 0, 3840, 2064);
        let s = fit_size(400.0, 2.0, wa);
        assert_eq!(s, sz(720, 800));
        let p = compute_position(mon, wa, r(3700, 2080, 48, 64), s, 2.0);
        assert_eq!(p, pos(3840 - 16 - 720, 2064 - 16 - 800));
        assert_inside(p, s, wa, 16);
    }

    #[test]
    fn multi_monitor_negative_coordinates() {
        // Secondary monitor left of and above the primary, 125%, bottom taskbar.
        let mon = r(-2560, -360, 2560, 1440);
        let wa = r(-2560, -360, 2560, 1380);
        let anchor = r(-600, 1030, 30, 40);
        let s = fit_size(500.0, 1.25, wa);
        assert_eq!(s, sz(450, 625));
        let p = compute_position(mon, wa, anchor, s, 1.25);
        assert_eq!(p, pos(-585 - 225, 1020 - 10 - 625));
        assert_inside(p, s, wa, 10);

        // Anchor at the left edge of the negative monitor clamps to its work area.
        let p = compute_position(mon, wa, r(-2560, 1030, 10, 40), s, 1.25);
        assert_eq!(p.x, -2560 + 10);

        // Monitor picking finds the negative-coordinate monitor.
        let rects = [MON, mon];
        assert_eq!(pick_rect(&rects, anchor), Some(1));
        assert_eq!(pick_rect(&rects, r(100, 100, 1, 1)), Some(0));
        // Off every monitor: nearest wins.
        assert_eq!(pick_rect(&rects, r(-3000, 0, 1, 1)), Some(1));
        assert_eq!(pick_rect(&[], anchor), None);
    }

    #[test]
    fn window_taller_than_work_area_pins_top() {
        let wa = r(0, 0, 1920, 1032);
        let s = sz(360, 1200);
        let p = compute_position(MON, wa, r(1500, 1040, 24, 32), s, 1.0);
        assert_eq!(p.y, 8);
        // fit_size caps the real height so the window fits with both gaps.
        let small = r(0, 0, 1280, 600);
        let s = fit_size(MAX_HEIGHT, 1.5, small);
        assert_eq!(s.height, 600 - 2 * 12);
    }

    #[test]
    fn auto_hide_uses_nearest_monitor_edge() {
        let s = sz(360, 400);
        // Anchor near the bottom.
        let p = compute_position(MON, MON, r(1500, 1070, 10, 10), s, 1.0);
        assert_eq!(p, pos(1505 - 180, 1080 - 8 - 400));
        // Anchor near the left edge.
        let p = compute_position(MON, MON, r(2, 500, 10, 10), s, 1.0);
        assert_eq!(p, pos(8, 505 - 200));
        // Anchor near the top.
        let p = compute_position(MON, MON, r(900, 0, 10, 10), s, 1.0);
        assert_eq!(p, pos(905 - 180, 8));
    }

    #[test]
    fn synthesized_anchor_sits_at_notification_area() {
        assert_eq!(synth_anchor(MON, r(0, 0, 1920, 1032)), r(1919, 1079, 1, 1));
        assert_eq!(synth_anchor(MON, r(0, 48, 1920, 1032)), r(1919, 0, 1, 1));
        assert_eq!(synth_anchor(MON, r(62, 0, 1858, 1080)), r(0, 1079, 1, 1));
        assert_eq!(synth_anchor(MON, r(0, 0, 1858, 1080)), r(1919, 1079, 1, 1));
        assert_eq!(synth_anchor(MON, MON), r(1919, 1079, 1, 1));
        // Synthesized anchor + bottom taskbar → bottom-right corner placement.
        let wa = r(0, 0, 1920, 1032);
        let s = sz(360, 400);
        let p = compute_position(MON, wa, synth_anchor(MON, wa), s, 1.0);
        assert_eq!(p, pos(1920 - 8 - 360, 1032 - 8 - 400));
        // Left taskbar → bottom-left, beside the taskbar.
        let wa = r(62, 0, 1858, 1080);
        let p = compute_position(MON, wa, synth_anchor(MON, wa), s, 1.0);
        assert_eq!(p, pos(70, 1080 - 8 - 400));
    }

    #[test]
    fn edge_inference() {
        assert_eq!(inset_edge(MON, MON), None);
        assert_eq!(inset_edge(MON, r(0, 0, 1920, 1032)), Some(Edge::Bottom));
        assert_eq!(inset_edge(MON, r(0, 48, 1920, 1032)), Some(Edge::Top));
        assert_eq!(inset_edge(MON, r(62, 0, 1858, 1080)), Some(Edge::Left));
        assert_eq!(inset_edge(MON, r(0, 0, 1858, 1080)), Some(Edge::Right));
        // Equal-distance auto-hide tie prefers Bottom.
        assert_eq!(taskbar_edge(MON, MON, r(1919, 1079, 1, 1)), Edge::Bottom);
    }
}
