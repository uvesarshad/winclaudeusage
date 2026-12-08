//! Tray icon rendering (plan §7.2): the percentage drawn into the icon, coloured by
//! band, crisp at 16/20/24/32 px; distinct looks for no cookie, expired and stale.
//!
//! FROZEN CONTRACT (wave 0): `IconState`, `render`.
//!
//! Design:
//! - `Percent`: bold digits filling a rounded-square badge in the band colour
//!   (green / orange / red; dark digits on orange, white otherwise). 100 % and
//!   above show a horizontally condensed "100". Stale data keeps the number but
//!   uses a neutral grey badge so it reads as "not live".
//! - `NoCookie`: the macOS 8-point spark glyph in a neutral colour that suits the
//!   taskbar (white on dark, near-black on light).
//! - `Expired`: the spark with a red "!" badge in the bottom-right corner.
//!
//! The font is loaded at runtime from `%WINDIR%\Fonts` (Segoe UI Bold, then
//! Semibold, then Arial Bold); Segoe UI may not be redistributed, so it is never
//! embedded. With no usable font the percentage becomes a filled bar gauge.
//!
//! Everything is drawn at 4× in a premultiplied pixmap, with stems, baselines and
//! badge edges snapped to whole output pixels, then box-filtered down and
//! un-premultiplied to straight RGBA.

use std::sync::OnceLock;

use ab_glyph::{Font, FontVec, OutlineCurve};
use cub_core::model::Band;
use tiny_skia::{FillRule, Mask, Paint, Path, PathBuilder, Pixmap, Rect, Transform};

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
pub fn render(state: &IconState, size: u32, dark_taskbar: bool) -> Vec<u8> {
    render_with(state, size, dark_taskbar, system_font())
}

// ------------------------------------------------------------------ palette

type Rgb = (u8, u8, u8);

const GREEN: Rgb = (0x16, 0xA3, 0x4A);
const ORANGE: Rgb = (0xF5, 0x9E, 0x0B);
const RED: Rgb = (0xE5, 0x48, 0x4D);
/// Stale badge: mid grey, distinct from every band on light and dark taskbars.
const STALE: Rgb = (0x73, 0x73, 0x73);
const WHITE: Rgb = (0xFF, 0xFF, 0xFF);
const INK_DARK: Rgb = (0x1A, 0x1A, 0x1A);

fn band_rgb(band: Band) -> Rgb {
    match band {
        Band::Green => GREEN,
        Band::Orange => ORANGE,
        Band::Red => RED,
    }
}

fn neutral_rgb(dark_taskbar: bool) -> Rgb {
    if dark_taskbar {
        WHITE
    } else {
        INK_DARK
    }
}

// ------------------------------------------------------------------ font

/// Font files tried in order (bold digits first).
const FONT_FILES: [&str; 3] = ["segoeuib.ttf", "seguisb.ttf", "arialbd.ttf"];

fn system_font() -> Option<&'static FontVec> {
    static FONT: OnceLock<Option<FontVec>> = OnceLock::new();
    FONT.get_or_init(load_system_font).as_ref()
}

fn load_system_font() -> Option<FontVec> {
    let windir = std::env::var_os("WINDIR")
        .or_else(|| std::env::var_os("SystemRoot"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
    for file in FONT_FILES {
        let path = windir.join("Fonts").join(file);
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        match FontVec::try_from_vec(bytes) {
            // Must actually have digit outlines to be useful.
            Ok(font) if font.outline(font.glyph_id('8')).is_some() => return Some(font),
            Ok(_) => log::warn!("tray icon font {} has no digit outlines", path.display()),
            Err(e) => log::warn!("tray icon font {} unreadable: {e}", path.display()),
        }
    }
    log::warn!("no tray icon font found; using the bar gauge");
    None
}

// ------------------------------------------------------------------ render

/// Supersampling factor per axis.
const SS: u32 = 4;
/// Largest icon we will draw (guards absurd sizes).
const MAX_SIZE: u32 = 256;

fn render_with(
    state: &IconState,
    size: u32,
    dark_taskbar: bool,
    font: Option<&FontVec>,
) -> Vec<u8> {
    let size = size.min(MAX_SIZE);
    if size == 0 {
        return Vec::new();
    }
    let Some(mut pm) = Pixmap::new(size * SS, size * SS) else {
        return vec![0; (size * size * 4) as usize];
    };
    let n = size as f32;
    let c = Canvas {
        ts: Transform::from_scale(SS as f32, SS as f32),
    };
    match state {
        IconState::NoCookie => {
            c.fill(
                &mut pm,
                &spark_path(0.0, 0.0, n),
                neutral_rgb(dark_taskbar),
                255,
            );
        }
        IconState::Expired => {
            c.fill(
                &mut pm,
                &spark_path(0.0, 0.0, n),
                neutral_rgb(dark_taskbar),
                255,
            );
            draw_warning_badge(&c, &mut pm, n);
        }
        IconState::Percent {
            percent,
            band,
            stale,
        } => {
            let badge = if *stale { STALE } else { band_rgb(*band) };
            match font {
                Some(f) => draw_number(&c, &mut pm, f, *percent, badge, n),
                None => draw_gauge(&c, &mut pm, *percent, badge, n),
            }
        }
    }
    downsample(&pm, size)
}

/// Draws in output-pixel coordinates onto the supersampled pixmap.
struct Canvas {
    ts: Transform,
}

impl Canvas {
    fn fill(&self, pm: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8) {
        self.fill_masked(pm, path, rgb, alpha, None);
    }

    fn fill_masked(&self, pm: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8, mask: Option<&Mask>) {
        let mut paint = Paint::default();
        paint.set_color_rgba8(rgb.0, rgb.1, rgb.2, alpha);
        paint.anti_alias = true;
        pm.fill_path(path, &paint, FillRule::Winding, self.ts, mask);
    }

    /// Punch a fully transparent hole.
    fn clear(&self, pm: &mut Pixmap, path: &Path) {
        let paint = Paint {
            blend_mode: tiny_skia::BlendMode::Clear,
            anti_alias: true,
            ..Default::default()
        };
        pm.fill_path(path, &paint, FillRule::Winding, self.ts, None);
    }
}

/// Rounded rectangle (output px).
fn rounded_rect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    // Cubic approximation of a quarter circle.
    let k = r * 0.552_284_8;
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn badge_radius(n: f32) -> f32 {
    (n * 0.22).round().max(2.0)
}

/// The macOS spark (`M8 1L9 6L13 3L10 7L15 8L10 9L13 13L9 10L8 15L7 10L3 13L6 9L1 8L6 7L3 3L7 6Z`)
/// mapped from its 16-unit box onto `(x, y, side)`. The inner vertices are pushed out
/// a little so the rays stay solid at 16 px.
fn spark_path(x: f32, y: f32, side: f32) -> Path {
    const OUTER: [(f32, f32); 8] = [
        (8.0, 1.0),
        (13.0, 3.0),
        (15.0, 8.0),
        (13.0, 13.0),
        (8.0, 15.0),
        (3.0, 13.0),
        (1.0, 8.0),
        (3.0, 3.0),
    ];
    const INNER: [(f32, f32); 8] = [
        (9.0, 6.0),
        (10.0, 7.0),
        (10.0, 9.0),
        (9.0, 10.0),
        (7.0, 10.0),
        (6.0, 9.0),
        (6.0, 7.0),
        (7.0, 6.0),
    ];
    const INNER_GROW: f32 = 1.2;
    // The glyph spans 1..15; stretch it to fill the box edge to edge.
    let map = |(px, py): (f32, f32)| {
        let u = (px - 1.0) / 14.0;
        let v = (py - 1.0) / 14.0;
        (x + u * side, y + v * side)
    };
    let mut pb = PathBuilder::new();
    for i in 0..8 {
        let o = map(OUTER[i]);
        let (ix, iy) = INNER[i];
        let inner = map((8.0 + (ix - 8.0) * INNER_GROW, 8.0 + (iy - 8.0) * INNER_GROW));
        if i == 0 {
            pb.move_to(o.0, o.1);
        } else {
            pb.line_to(o.0, o.1);
        }
        pb.line_to(inner.0, inner.1);
    }
    pb.close();
    pb.finish().expect("spark path is non-empty")
}

/// Red circle with a white "!" in the bottom-right corner, cut out from the glyph
/// beneath by a transparent ring so it stays separate at 16 px.
fn draw_warning_badge(c: &Canvas, pm: &mut Pixmap, n: f32) {
    let d = (n * 0.6).round(); // badge diameter
    let r = d / 2.0;
    let (cx, cy) = (n - r, n - r);
    let ring = (n / 16.0).max(1.0);
    if let Some(hole) = PathBuilder::from_circle(cx, cy, r + ring) {
        c.clear(pm, &hole);
    }
    if let Some(dot) = PathBuilder::from_circle(cx, cy, r) {
        c.fill(pm, &dot, RED, 255);
    }
    // "!" stem and dot, snapped so the stem is a whole number of pixels wide.
    let sw = (d * 0.2).round().max(1.0);
    let sx = (cx - sw / 2.0).round();
    let top = (cy - r * 0.7).round();
    let dot_h = sw;
    let gap = (d * 0.07).round().max(1.0);
    let bottom_dot = (cy + r * 0.7).round();
    let stem_bottom = bottom_dot - dot_h - gap;
    if let Some(stem) = Rect::from_ltrb(sx, top, sx + sw, stem_bottom) {
        c.fill(pm, &PathBuilder::from_rect(stem), WHITE, 255);
    }
    if let Some(dot) = Rect::from_ltrb(sx, bottom_dot - dot_h, sx + sw, bottom_dot) {
        c.fill(pm, &PathBuilder::from_rect(dot), WHITE, 255);
    }
}

fn label(percent: i64) -> String {
    percent.clamp(0, 100).to_string()
}

fn text_rgb(badge: Rgb) -> Rgb {
    if badge == ORANGE {
        INK_DARK
    } else {
        WHITE
    }
}

/// Least horizontal squeeze before we shrink the digits instead.
const MIN_CONDENSE: f32 = 0.66;

fn draw_number(c: &Canvas, pm: &mut Pixmap, font: &FontVec, percent: i64, badge: Rgb, n: f32) {
    let Some(bg) = rounded_rect(0.0, 0.0, n, n, badge_radius(n)) else {
        return;
    };
    c.fill(pm, &bg, badge, 255);

    let text = label(percent);
    let ids: Vec<_> = text.chars().map(|ch| font.glyph_id(ch)).collect();
    // Figure height: the flat top of "1" (round digits overshoot it slightly).
    let fig_h = font
        .outline(font.glyph_id('1'))
        .map(|o| o.bounds.min.y) // y-up: `min.y` holds the glyph's top
        .filter(|h| *h > 0.0)
        .unwrap_or_else(|| font.units_per_em().unwrap_or(1000.0) * 0.7);

    // Lay out in font units; tighten tracking a touch for 3 digits.
    let upem = font.units_per_em().unwrap_or(1000.0);
    let tracking = if ids.len() >= 3 { -0.03 * upem } else { 0.0 };
    let mut pen = 0.0f32;
    let mut placed = Vec::with_capacity(ids.len());
    let (mut ink_l, mut ink_r) = (f32::MAX, f32::MIN);
    for (i, id) in ids.iter().enumerate() {
        if i > 0 {
            pen += font.kern_unscaled(ids[i - 1], *id) + tracking;
        }
        if let Some(o) = font.outline(*id) {
            ink_l = ink_l.min(pen + o.bounds.min.x);
            ink_r = ink_r.max(pen + o.bounds.max.x);
            placed.push((pen, o));
        }
        pen += font.h_advance_unscaled(*id);
    }
    if placed.is_empty() || ink_r <= ink_l {
        return;
    }
    let ink_w = ink_r - ink_l;

    // Box the digits sit in (output px). Small inset so they nearly fill the badge.
    let inset = (n * 0.07).round().max(1.0);
    let box_w = n - 2.0 * inset;
    let mut h = (n * 0.7).round();
    let (sx, sy) = loop {
        let sy = h / fig_h;
        let sx = sy.min(box_w / ink_w);
        if sx >= sy * MIN_CONDENSE || h <= 4.0 {
            break (sx, sy);
        }
        h -= 1.0;
    };

    // Snap: ink left edge and baseline on whole pixels; figure height is whole px.
    let left = ((n - ink_w * sx) / 2.0).round();
    let origin_x = left - ink_l * sx;
    let baseline = ((n + h) / 2.0).round();

    let mut pb = PathBuilder::new();
    for (pen, o) in &placed {
        let tx = |p: ab_glyph::Point| (origin_x + (pen + p.x) * sx, baseline - p.y * sy);
        let mut last: Option<(f32, f32)> = None;
        for curve in &o.curves {
            let (start, end) = match curve {
                OutlineCurve::Line(a, b)
                | OutlineCurve::Quad(a, _, b)
                | OutlineCurve::Cubic(a, _, _, b) => (tx(*a), tx(*b)),
            };
            if last.is_none_or(|l| (l.0 - start.0).abs() > 1e-3 || (l.1 - start.1).abs() > 1e-3) {
                if last.is_some() {
                    pb.close();
                }
                pb.move_to(start.0, start.1);
            }
            match curve {
                OutlineCurve::Line(_, _) => pb.line_to(end.0, end.1),
                OutlineCurve::Quad(_, q, _) => {
                    let q = tx(*q);
                    pb.quad_to(q.0, q.1, end.0, end.1);
                }
                OutlineCurve::Cubic(_, c1, c2, _) => {
                    let (c1, c2) = (tx(*c1), tx(*c2));
                    pb.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
                }
            }
            last = Some(end);
        }
        if last.is_some() {
            pb.close();
        }
    }
    if let Some(path) = pb.finish() {
        c.fill(pm, &path, text_rgb(badge), 255);
    }
}

/// No-font fallback: a rounded badge, faint in the band colour, filled from the
/// bottom in proportion to the percentage.
fn draw_gauge(c: &Canvas, pm: &mut Pixmap, percent: i64, badge: Rgb, n: f32) {
    let Some(bg) = rounded_rect(0.0, 0.0, n, n, badge_radius(n)) else {
        return;
    };
    c.fill(pm, &bg, badge, 90);
    let mut mask = match Mask::new(pm.width(), pm.height()) {
        Some(m) => m,
        None => return,
    };
    mask.fill_path(&bg, FillRule::Winding, true, c.ts);
    let p = percent.clamp(0, 100) as f32 / 100.0;
    // At least one pixel row so 0-few % still shows something.
    let fill_h = (n * p).round().max(1.0);
    if let Some(r) = Rect::from_ltrb(0.0, n - fill_h, n, n) {
        c.fill_masked(pm, &PathBuilder::from_rect(r), badge, 255, Some(&mask));
    }
}

/// Box-filter the SS× premultiplied pixmap to `size`, returning straight RGBA8.
fn downsample(pm: &Pixmap, size: u32) -> Vec<u8> {
    let src = pm.data();
    let sw = (size * SS) as usize;
    let size = size as usize;
    let ss = SS as usize;
    let count = (ss * ss) as u32;
    let mut out = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0u32; 4];
            for dy in 0..ss {
                let row = (y * ss + dy) * sw;
                for dx in 0..ss {
                    let i = (row + x * ss + dx) * 4;
                    for (a, s) in acc.iter_mut().zip(&src[i..i + 4]) {
                        *a += *s as u32;
                    }
                }
            }
            let o = (y * size + x) * 4;
            // Average alpha (rounded), then un-premultiply colour against the summed alpha.
            let a_sum = acc[3];
            let a = (a_sum + count / 2) / count;
            if a == 0 {
                continue;
            }
            for ch in 0..3 {
                out[o + ch] = ((acc[ch] * 255 + a_sum / 2) / a_sum).min(255) as u8;
            }
            out[o + 3] = a as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [u32; 4] = [16, 20, 24, 32];

    fn states() -> Vec<(&'static str, IconState)> {
        let p = |percent, band, stale| IconState::Percent {
            percent,
            band,
            stale,
        };
        vec![
            ("nocookie", IconState::NoCookie),
            ("expired", IconState::Expired),
            ("p0", p(0, Band::Green, false)),
            ("p7", p(7, Band::Green, false)),
            ("p42", p(42, Band::Green, false)),
            ("p88", p(88, Band::Orange, false)),
            ("p75", p(75, Band::Orange, false)),
            ("p96", p(96, Band::Red, false)),
            ("p100", p(100, Band::Red, false)),
            ("p130", p(130, Band::Red, false)),
            ("p42stale", p(42, Band::Green, true)),
            ("p96stale", p(96, Band::Red, true)),
        ]
    }

    fn has_colour(buf: &[u8], rgb: Rgb) -> bool {
        buf.as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[3] == 255 && p[0] == rgb.0 && p[1] == rgb.1 && p[2] == rgb.2)
    }

    fn opaque(buf: &[u8]) -> usize {
        buf.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count()
    }

    #[test]
    fn buffer_size_and_alpha_for_every_state_and_size() {
        for dark in [true, false] {
            for size in SIZES {
                for (name, st) in states() {
                    let buf = render(&st, size, dark);
                    assert_eq!(buf.len(), (size * size * 4) as usize, "{name}@{size}");
                    assert!(opaque(&buf) > 0, "{name}@{size} is empty");
                }
            }
        }
    }

    #[test]
    fn band_colour_present() {
        for size in SIZES {
            for (band, rgb) in [
                (Band::Green, GREEN),
                (Band::Orange, ORANGE),
                (Band::Red, RED),
            ] {
                let st = IconState::Percent {
                    percent: 50,
                    band,
                    stale: false,
                };
                assert!(has_colour(&render(&st, size, true), rgb), "{band:?}@{size}");
                // Fallback gauge too.
                assert!(
                    has_colour(&render_with(&st, size, true, None), rgb),
                    "gauge {band:?}@{size}"
                );
            }
        }
    }

    #[test]
    fn stale_uses_grey_not_band() {
        for size in SIZES {
            let st = IconState::Percent {
                percent: 50,
                band: Band::Green,
                stale: true,
            };
            let buf = render(&st, size, true);
            assert!(has_colour(&buf, STALE));
            assert!(!has_colour(&buf, GREEN));
        }
    }

    #[test]
    fn digits_are_drawn_when_font_available() {
        if system_font().is_none() {
            return; // no Windows fonts on this machine; the gauge test covers it
        }
        for size in SIZES {
            let st = IconState::Percent {
                percent: 42,
                band: Band::Green,
                stale: false,
            };
            let buf = render(&st, size, true);
            assert!(has_colour(&buf, WHITE), "white digits @{size}");
            let st = IconState::Percent {
                percent: 80,
                band: Band::Orange,
                stale: false,
            };
            let buf = render(&st, size, true);
            assert!(has_colour(&buf, INK_DARK), "dark digits on orange @{size}");
            // Different numbers give different pictures.
            let a = render(
                &IconState::Percent {
                    percent: 12,
                    band: Band::Green,
                    stale: false,
                },
                size,
                true,
            );
            let b = render(
                &IconState::Percent {
                    percent: 13,
                    band: Band::Green,
                    stale: false,
                },
                size,
                true,
            );
            assert_ne!(a, b);
        }
    }

    #[test]
    fn neutral_glyph_follows_taskbar() {
        for size in SIZES {
            assert!(has_colour(&render(&IconState::NoCookie, size, true), WHITE));
            assert!(has_colour(
                &render(&IconState::NoCookie, size, false),
                INK_DARK
            ));
            let exp = render(&IconState::Expired, size, false);
            assert!(has_colour(&exp, RED) && has_colour(&exp, INK_DARK));
        }
    }

    #[test]
    fn gauge_fill_grows_with_percent() {
        let low = render_with(
            &IconState::Percent {
                percent: 10,
                band: Band::Green,
                stale: false,
            },
            24,
            true,
            None,
        );
        let high = render_with(
            &IconState::Percent {
                percent: 90,
                band: Band::Green,
                stale: false,
            },
            24,
            true,
            None,
        );
        let full = |b: &[u8]| b.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
        assert!(full(&high) > full(&low));
    }

    #[test]
    fn zero_and_huge_sizes_do_not_panic() {
        assert!(render(&IconState::NoCookie, 0, true).is_empty());
        assert_eq!(
            render(&IconState::Expired, 1000, true).len(),
            (MAX_SIZE * MAX_SIZE * 4) as usize
        );
        let _ = render(
            &IconState::Percent {
                percent: -5,
                band: Band::Green,
                stale: false,
            },
            16,
            true,
        );
    }

    /// Writes PNG samples of every state × size (on light and dark backgrounds,
    /// plus an 8× nearest-neighbour zoom) to `target/tray-icon-samples/`.
    /// Run: `cargo test -p claudeusagebar --lib tray_icon::tests::write_samples -- --ignored`
    #[test]
    #[ignore]
    fn write_samples() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("target")
            .join("tray-icon-samples");
        let dir = std::env::var_os("CARGO_TARGET_DIR")
            .map(|t| std::path::PathBuf::from(t).join("tray-icon-samples"))
            .unwrap_or(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sts = states();
        let zoom = 8u32;
        let pad = 4u32;
        let cols = sts.len() as u32;
        let row_h: u32 = SIZES.iter().map(|s| s + pad).sum::<u32>() + pad;
        for (dark, fname) in [(true, "dark"), (false, "light")] {
            for (font_on, suffix) in [(true, ""), (false, "-gauge")] {
                let bg = if dark {
                    [0x20u8, 0x20, 0x20]
                } else {
                    [0xF3u8, 0xF3, 0xF3]
                };
                let cell = 32 + pad;
                let w = cols * cell + pad;
                let h = row_h;
                let mut img = Pixmap::new(w * zoom, h * zoom).unwrap();
                let mut one = Pixmap::new(w, h).unwrap();
                one.fill(tiny_skia::Color::from_rgba8(bg[0], bg[1], bg[2], 255));
                let mut y = pad;
                for size in SIZES {
                    for (ci, (_, st)) in sts.iter().enumerate() {
                        let buf = if font_on {
                            render(st, size, dark)
                        } else {
                            render_with(st, size, dark, None)
                        };
                        let x0 = pad + ci as u32 * cell;
                        for py in 0..size {
                            for px in 0..size {
                                let i = ((py * size + px) * 4) as usize;
                                let a = buf[i + 3] as u32;
                                let blend = |s: u8, d: u8| {
                                    ((s as u32 * a + d as u32 * (255 - a)) / 255) as u8
                                };
                                let col = tiny_skia::ColorU8::from_rgba(
                                    blend(buf[i], bg[0]),
                                    blend(buf[i + 1], bg[1]),
                                    blend(buf[i + 2], bg[2]),
                                    255,
                                );
                                let idx = ((y + py) * w + x0 + px) as usize;
                                one.pixels_mut()[idx] = col.premultiply();
                            }
                        }
                    }
                    y += size + pad;
                }
                for yy in 0..h * zoom {
                    for xx in 0..w * zoom {
                        let s = one.pixels()[((yy / zoom) * w + xx / zoom) as usize];
                        img.pixels_mut()[(yy * w * zoom + xx) as usize] = s;
                    }
                }
                one.save_png(dir.join(format!("{fname}{suffix}-1x.png")))
                    .unwrap();
                img.save_png(dir.join(format!("{fname}{suffix}-8x.png")))
                    .unwrap();
            }
        }
        eprintln!("samples in {}", dir.display());
    }
}
