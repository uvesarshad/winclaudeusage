//! The flyout window (plan §6, §7.1): borderless, 360 px wide (DPI-scaled), height
//! follows content up to 600 px, anchored to the tray icon on any taskbar edge and
//! monitor, never off-screen; hides on focus loss and Esc.
//!
//! FROZEN CONTRACT (wave 0): signatures below.

use tauri::{AppHandle, PhysicalPosition, PhysicalSize};

pub const FLYOUT_LABEL: &str = "flyout";
/// Logical (CSS px) width.
pub const WIDTH: f64 = 360.0;
/// Logical max height; content scrolls past this.
pub const MAX_HEIGHT: f64 = 600.0;
pub const MIN_HEIGHT: f64 = 100.0;

/// A physical-pixel rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PxRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Create the hidden flyout window (call once in setup).
pub fn create(_app: &AppHandle) -> tauri::Result<()> {
    todo!("wave 1: flyout")
}

/// Show and focus, anchored to `anchor` (tray icon rect) or the last known anchor,
/// or the primary monitor's notification-area corner.
pub fn show(_app: &AppHandle, _anchor: Option<PxRect>) {
    todo!("wave 1: flyout")
}

pub fn hide(_app: &AppHandle) {
    todo!("wave 1: flyout")
}

/// Toggle. A click on the tray icon that arrives right after a focus-loss hide
/// must not reopen it.
pub fn toggle(_app: &AppHandle, _anchor: Option<PxRect>) {
    todo!("wave 1: flyout")
}

pub fn is_visible(_app: &AppHandle) -> bool {
    todo!("wave 1: flyout")
}

/// UI reports its content height (CSS px); clamp to MIN..=MAX and re-anchor.
pub fn set_content_height(_app: &AppHandle, _css_px: f64) {
    todo!("wave 1: flyout")
}

/// Pure placement: given the monitor's full rect and work area (physical px), the
/// anchor rect and the window size, return the top-left so the window sits next to
/// the anchor on the taskbar's edge (bottom/top/left/right, inferred from where the
/// work area is inset) and is clamped fully inside the work area. 8 logical px gap.
pub fn compute_position(
    _monitor: PxRect,
    _work_area: PxRect,
    _anchor: PxRect,
    _size: PhysicalSize<u32>,
    _scale: f64,
) -> PhysicalPosition<i32> {
    todo!("wave 1: flyout")
}
