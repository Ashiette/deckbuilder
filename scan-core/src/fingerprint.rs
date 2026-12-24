//! The fingerprint of a card's picture: 256 yes/no answers about its broad shapes of light and dark
//! (the signs of the low frequencies of a cosine transform, like the "perceptual hashes" of other
//! card scanners). Half describe the art window, half the whole card, so the same art in two frames
//! can still be told apart. A photo keeps the strength of each answer too: weak ones count less.

use crate::image::{Gray, Homography, Quad};
use std::sync::LazyLock;

/// Bytes of one stored fingerprint: the art, then the whole card.
pub const BYTES: usize = 32;
const BITS: usize = 128;
/// Points sampled across and down each part.
const N: usize = 32;
/// Where the art is on nearly every frame since 1993 (x0, y0, x1, y1).
const ART: [f32; 4] = [0.09, 0.12, 0.91, 0.53];
/// A little inside the edge, so the background never counts.
const CARD: [f32; 4] = [0.03, 0.02, 0.97, 0.98];

/// The frequencies used, lowest first: (across, down).
static ORDER: LazyLock<Vec<(usize, usize)>> = LazyLock::new(|| {
    let mut all: Vec<(usize, usize)> = (0..N).flat_map(|v| (0..N).map(move |u| (u, v))).filter(|&(u, v)| u + v > 0).collect();
    all.sort_by_key(|&(u, v)| (u * u + v * v, u));
    all.truncate(BITS);
    all
});
static COS: LazyLock<Vec<[f32; N]>> = LazyLock::new(|| {
    (0..N).map(|u| std::array::from_fn(|x| (std::f32::consts::PI * u as f32 * (x as f32 + 0.5) / N as f32).cos())).collect()
});

pub struct Fingerprint {
    pub bits: [u8; BYTES],
    /// How sure each answer is (0 to 2).
    pub weight: [f32; BITS * 2],
}

fn part(img: &Gray, m: &Homography, area: [f32; 4], bits: &mut [u8], weight: &mut [f32]) {
    let mut grid = [[0.0f32; N]; N];
    for (y, row) in grid.iter_mut().enumerate() {
        for (x, v) in row.iter_mut().enumerate() {
            // Four samples per point: enough once the picture has been shrunk.
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = m.map([
                    area[0] + (area[2] - area[0]) * (x as f32 + dx) / N as f32,
                    area[1] + (area[3] - area[1]) * (y as f32 + dy) / N as f32,
                ]);
                *v += img.at(p[0] - 0.5, p[1] - 0.5);
            }
        }
    }
    const M: usize = 14;
    let mut rows = [[0.0f32; M]; N];
    for y in 0..N {
        for (u, r) in rows[y].iter_mut().enumerate() {
            *r = grid[y].iter().zip(&COS[u]).map(|(a, b)| a * b).sum();
        }
    }
    let mut mean = 0.0;
    for (i, &(u, v)) in ORDER.iter().enumerate() {
        debug_assert!(u < M && v < M);
        let c: f32 = (0..N).map(|y| rows[y][u] * COS[v][y]).sum();
        if c > 0.0 {
            bits[i / 8] |= 1 << (i % 8);
        }
        weight[i] = c.abs();
        mean += c.abs() / BITS as f32;
    }
    for w in weight.iter_mut() {
        *w = (*w / mean.max(1e-3)).min(2.0);
    }
}

/// The fingerprint of the card with these corners.
pub fn fingerprint(img: &Gray, card: &Quad) -> Fingerprint {
    let m = Homography::unit_to(card);
    let mut f = Fingerprint { bits: [0; BYTES], weight: [0.0; BITS * 2] };
    let (a, b) = f.bits.split_at_mut(BYTES / 2);
    let (wa, wb) = f.weight.split_at_mut(BITS);
    part(img, &m, ART, a, wa);
    part(img, &m, CARD, b, wb);
    f
}

/// Compares one photo with many stored fingerprints: 32 look-ups each.
pub struct Matcher {
    bits: [u8; BYTES],
    tables: Vec<[u16; 256]>,
}

impl Matcher {
    pub fn new(f: &Fingerprint) -> Matcher {
        let total = |r: std::ops::Range<usize>| f.weight[r].iter().sum::<f32>().max(1e-3);
        let (art, card) = (total(0..BITS), total(BITS..BITS * 2));
        let tables = (0..BYTES)
            .map(|b| {
                let scale = if b < BYTES / 2 { 1000.0 / art } else { 1000.0 / card };
                std::array::from_fn(|v| {
                    let differ = v as u8 ^ f.bits[b];
                    let s: f32 = (0..8).filter(|i| differ >> i & 1 == 1).map(|i| f.weight[b * 8 + i]).sum();
                    (s * scale).round() as u16
                })
            })
            .collect();
        Matcher { tables, bits: f.bits }
    }

    pub fn bits(&self) -> &[u8; BYTES] {
        &self.bits
    }

    /// How different (art, whole card): 0 = the same, about 500 = unrelated.
    pub fn differences(&self, stored: &[u8]) -> (u16, u16) {
        let sum = |r: std::ops::Range<usize>| r.map(|i| self.tables[i][stored[i] as usize]).sum();
        (sum(0..BYTES / 2), sum(BYTES / 2..BYTES))
    }

    /// Both mixed (`index::mix`), or the most there is as soon as the art alone is over the limit.
    #[inline]
    pub fn within(&self, stored: &[u8], limit: u16) -> u16 {
        let sum = |r: std::ops::Range<usize>| -> u16 { r.map(|i| self.tables[i][stored[i] as usize]).sum() };
        let art = sum(0..BYTES / 2);
        if art as u32 * 6 / 10 >= limit as u32 { u16::MAX } else { crate::index::mix((art, sum(BYTES / 2..BYTES))) }
    }
}
