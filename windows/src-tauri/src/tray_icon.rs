//! Tray icon rendering (plan §7.2): the percentage drawn into the icon, coloured by
//! band, crisp at 16/20/24/32 px; distinct looks for no cookie, expired and stale.
//!
//! FROZEN CONTRACT (wave 0): `IconState`, `render`.

use cub_core::model::Band;

#[derive(Debug, Clone, PartialEq)]
pub enum IconState {
    /// No cookie yet: neutral app glyph.
    NoCookie,
    /// Cookie expired: glyph with a warning mark.
    Expired,
    /// A number to show. `stale` dims it (last data, fetch failing).
    Percent {
        percent: i64,
        band: Band,
        stale: bool,
    },
}

/// Render `state` as straight (non-premultiplied) RGBA8, `size`×`size` pixels.
/// `dark_taskbar` picks a legible foreground for neutral parts.
pub fn render(_state: &IconState, _size: u32, _dark_taskbar: bool) -> Vec<u8> {
    todo!("wave 1: tray icon")
}
