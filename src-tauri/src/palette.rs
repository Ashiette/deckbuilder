//! Theme colours taken from a commander's art (phase 13): the tint of the glass and background, and the
//! accent for buttons and highlights. Computed once per art crop and kept in `art_palette` (never synced:
//! it can always be computed again).
//!
//! The rule, agreed with Warren on the mock-ups:
//! - tint: the hue covering most of the picture (12 hue slices of 30°, weighted by how colourful each pixel is);
//! - accent: the most common vivid hue is the main colour. If the picture also has a clear second vivid
//!   colour (at least 60° away, at least 1 % of the pixels), the accent is that colour. Otherwise a cool main
//!   colour gets its near-complement (+140°) and a warm one (330°–75°) a lighter shade of itself (+12°);
//! - a picture with no vivid colour at all gets the app's purple (280°).
//!
//! Hues are HSL hues in degrees, as the interface uses them in `hsl()`.

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Palette {
    pub tint: u16,
    pub accent: u16,
    /// The accent is a lighter shade of a warm colour: the interface lifts its lightness a step.
    pub light: bool,
}

/// Used when there is no art (no commander) or it cannot be read: the design's teal and purple.
pub const DEFAULT: Palette = Palette { tint: 225, accent: 280, light: false };

const VIVID: f32 = 0.25; // chroma (max − min of r, g, b, 0–1) from which a pixel counts as vivid
const SHARE: f32 = 0.01; // share of all pixels a vivid colour needs
const GREY_ACCENT: u16 = 280;

/// Hue (0–360), chroma and lightness (0–1) of an sRGB pixel.
fn hcl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let c = mx - mn;
    let l = (mx + mn) / 2.0;
    if c == 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if mx == r {
        ((g - b) / c).rem_euclid(6.0)
    } else if mx == g {
        (b - r) / c + 2.0
    } else {
        (r - g) / c + 4.0
    };
    (h * 60.0, c, l)
}

/// Average of hues on the colour wheel (359° and 1° average to 0°, not 180°).
fn circular_mean(sum: (f32, f32)) -> u16 {
    (sum.1.atan2(sum.0).to_degrees().rem_euclid(360.0).round() as u16) % 360
}

fn add(sum: &mut (f32, f32), h: f32) {
    let r = h.to_radians();
    sum.0 += r.cos();
    sum.1 += r.sin();
}

fn distance(a: u16, b: u16) -> u16 {
    let d = (a as i32 - b as i32).rem_euclid(360);
    d.min(360 - d) as u16
}

/// The palette of a picture given as its pixels.
pub fn from_pixels(pixels: impl IntoIterator<Item = (u8, u8, u8)>) -> Palette {
    let mut n = 0usize;
    let mut weight = [0f32; 12]; // colourfulness per hue slice, for the tint
    let mut tint_sum = [(0f32, 0f32); 12];
    let mut vivid = [0usize; 12];
    let mut vivid_sum = [(0f32, 0f32); 12];
    for (r, g, b) in pixels {
        n += 1;
        let (h, c, l) = hcl(r, g, b);
        if c < 0.05 {
            continue;
        }
        let k = (h / 30.0) as usize % 12;
        weight[k] += c;
        add(&mut tint_sum[k], h);
        if c >= VIVID && l > 0.15 && l < 0.85 {
            vivid[k] += 1;
            add(&mut vivid_sum[k], h);
        }
    }
    if n == 0 {
        return DEFAULT;
    }
    let top = (0..12).max_by(|&a, &b| weight[a].total_cmp(&weight[b])).unwrap();
    let tint = if weight[top] > 0.0 { circular_mean(tint_sum[top]) } else { DEFAULT.tint };

    let mut order: Vec<usize> = (0..12).collect();
    order.sort_by(|&a, &b| vivid[b].cmp(&vivid[a]));
    let enough = |k: usize| vivid[k] as f32 >= SHARE * n as f32;
    let main = order[0];
    if !enough(main) {
        return Palette { tint, accent: GREY_ACCENT, light: false };
    }
    let main_hue = circular_mean(vivid_sum[main]);
    for &k in &order[1..] {
        if !enough(k) {
            break;
        }
        let hue = circular_mean(vivid_sum[k]);
        if distance(hue, main_hue) >= 60 {
            return Palette { tint, accent: hue, light: false };
        }
    }
    if main_hue >= 330 || main_hue <= 75 {
        Palette { tint, accent: (main_hue + 12) % 360, light: true }
    } else {
        Palette { tint, accent: (main_hue + 140) % 360, light: false }
    }
}

/// The main vivid colours of a picture, most common first: up to three hues at least 40° apart, each
/// covering at least 1 % of the picture. Offered as accents in a deck's colours sheet (round 33).
pub fn vivid_hues(pixels: impl IntoIterator<Item = (u8, u8, u8)>) -> Vec<u16> {
    let mut n = 0usize;
    let mut vivid = [0usize; 12];
    let mut sum = [(0f32, 0f32); 12];
    for (r, g, b) in pixels {
        n += 1;
        let (h, c, l) = hcl(r, g, b);
        if c >= VIVID && l > 0.15 && l < 0.85 {
            let k = (h / 30.0) as usize % 12;
            vivid[k] += 1;
            add(&mut sum[k], h);
        }
    }
    let mut order: Vec<usize> = (0..12).filter(|&k| n > 0 && vivid[k] as f32 >= SHARE * n as f32).collect();
    order.sort_by(|&a, &b| vivid[b].cmp(&vivid[a]));
    let mut out: Vec<u16> = Vec::new();
    for k in order {
        let hue = circular_mean(sum[k]);
        if out.iter().all(|&o| distance(o, hue) >= 40) {
            out.push(hue);
        }
        if out.len() == 3 {
            break;
        }
    }
    out
}

/// The palette of a JPEG picture (Scryfall's art crops are JPEG).
pub fn from_jpeg(bytes: &[u8]) -> Option<Palette> {
    Some(from_pixels(jpeg_pixels(bytes)?))
}

/// The pixels of a JPEG picture. About 160 pixels across are read, which is plenty for proportions of
/// colours and keeps it quick on a phone.
pub fn jpeg_pixels(bytes: &[u8]) -> Option<Vec<(u8, u8, u8)>> {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    let data = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let step = (w / 160).max(1);
    let px = |x: usize, y: usize| -> (u8, u8, u8) {
        match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => {
                let i = (y * w + x) * 3;
                (data[i], data[i + 1], data[i + 2])
            }
            jpeg_decoder::PixelFormat::L8 => {
                let v = data[y * w + x];
                (v, v, v)
            }
            _ => (0, 0, 0),
        }
    };
    if !matches!(info.pixel_format, jpeg_decoder::PixelFormat::RGB24 | jpeg_decoder::PixelFormat::L8) {
        return None;
    }
    Some((0..h).step_by(step).flat_map(|y| (0..w).step_by(step).map(move |x| (x, y))).map(|(x, y)| px(x, y)).collect())
}

/// The palette kept for an art crop, if it was computed before.
pub fn stored(conn: &Connection, scryfall_id: &str) -> rusqlite::Result<Option<Palette>> {
    conn.query_row("SELECT tint, accent, light FROM art_palette WHERE scryfall_id = ?1", [scryfall_id], |r| {
        Ok(Palette { tint: r.get(0)?, accent: r.get(1)?, light: r.get(2)? })
    })
    .optional()
}

pub fn store(conn: &Connection, scryfall_id: &str, p: Palette) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO art_palette (scryfall_id, tint, accent, light) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![scryfall_id, p.tint, p.accent, p.light],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(parts: &[((u8, u8, u8), usize)]) -> Vec<(u8, u8, u8)> {
        parts.iter().flat_map(|&(c, n)| std::iter::repeat(c).take(n)).collect()
    }

    #[test]
    fn grey_art_gets_the_purple() {
        let p = from_pixels(picture(&[((40, 44, 52), 900), ((120, 122, 128), 100)]));
        assert_eq!(p.accent, 280);
        assert!(!p.light);
    }

    #[test]
    fn cool_main_colour_gets_its_near_complement() {
        // Mostly dark blue with a green figure: tint blue-ish, accent green + 140° (purple).
        let p = from_pixels(picture(&[((20, 30, 70), 850), ((40, 160, 110), 150)]));
        assert!(distance(p.tint, 228) <= 6, "tint {}", p.tint);
        assert!(distance(p.accent, (155 + 140) % 360) <= 6, "accent {}", p.accent);
    }

    #[test]
    fn warm_main_colour_gets_a_lighter_shade_of_itself() {
        let p = from_pixels(picture(&[((200, 90, 30), 600), ((60, 40, 30), 400)]));
        assert!(p.light);
        assert!(distance(p.accent, 22 + 12) <= 4, "accent {}", p.accent);
    }

    #[test]
    fn a_clear_second_colour_is_used() {
        // Blue picture with 5 % of strong red: the red wins over the complement.
        let p = from_pixels(picture(&[((30, 80, 200), 600), ((20, 30, 60), 350), ((210, 40, 40), 50)]));
        assert!(distance(p.accent, 0) <= 4, "accent {}", p.accent);
    }

    #[test]
    fn a_tiny_second_colour_is_ignored() {
        let p = from_pixels(picture(&[((30, 80, 200), 600), ((20, 30, 60), 395), ((210, 40, 40), 5)]));
        assert!(distance(p.accent, (221 + 140) % 360) <= 6, "accent {}", p.accent);
    }

    #[test]
    fn kept_in_the_database() {
        let conn = crate::db::open_in_memory().unwrap();
        assert_eq!(stored(&conn, "x").unwrap(), None);
        let p = Palette { tint: 222, accent: 302, light: false };
        store(&conn, "x", p).unwrap();
        assert_eq!(stored(&conn, "x").unwrap(), Some(p));
    }

    #[test]
    fn vivid_hues_most_common_first_and_apart() {
        // Mostly blue, some red, a little orange (too close to red), a speck of green (too small).
        let hues = vivid_hues(picture(&[
            ((30, 80, 200), 500),
            ((210, 40, 40), 200),
            ((220, 80, 40), 100),
            ((40, 160, 60), 5),
            ((20, 20, 25), 195),
        ]));
        assert_eq!(hues.len(), 2, "{hues:?}");
        assert!(distance(hues[0], 221) <= 6 && distance(hues[1], 0) <= 6, "{hues:?}");
        assert!(vivid_hues(picture(&[((90, 90, 90), 100)])).is_empty());
    }

    #[test]
    fn hues_wrap_around_the_wheel() {
        assert_eq!(distance(350, 10), 20);
        let mut s = (0.0, 0.0);
        add(&mut s, 350.0);
        add(&mut s, 10.0);
        assert_eq!(circular_mean(s), 0);
    }
}
