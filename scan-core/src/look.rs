//! The fingerprint of a card's picture: 256 yes/no answers. A small network of our own gives them
//! (train/look.py): it saw every card photographed badly on purpose (lamps, sleeves, foil shine, shadows,
//! blur, corners a little off) and learnt to give the same answers as for the clean picture, and others
//! for other cards. For a photo it also says how sure each answer is: weak ones count less.

use crate::image::{Homography, Quad, Rgb};
use std::sync::LazyLock;

/// Bytes of one stored fingerprint.
pub const BYTES: usize = 32;
const BITS: usize = BYTES * 8;
/// Points across and down.
const W: usize = 32;
const H: usize = 44;
/// A little inside the edge, so the background hardly counts.
const AREA: [f32; 4] = [0.03, 0.02, 0.97, 0.98];
const INPUTS: usize = W * H + W * H / 2;
const MAGIC: &[u8; 8] = b"KHLOOK02";

struct Net {
    hidden: usize,
    tables: [Vec<f32>; 4],
}

impl Net {
    fn answers(&self, x: &[f32]) -> Fingerprint {
        debug_assert_eq!(self.tables[1].len(), self.hidden);
        let t = &self.tables;
        let o = layer(&layer(x, &t[0], &t[1], true), &t[2], &t[3], false);
        let mut f = Fingerprint { bits: [0; BYTES], weight: [0.0; BITS] };
        for (i, v) in o.iter().enumerate() {
            if *v > 0.0 {
                f.bits[i / 8] |= 1 << (i % 8);
            }
            f.weight[i] = v.abs();
        }
        f
    }
}

static NET: LazyLock<Net> = LazyLock::new(|| {
    let mut b = include_bytes!("../data/look.bin").strip_prefix(MAGIC).expect("the fingerprint's network");
    // The file is only its four tables: its length gives the size of the middle layer.
    let hidden = (b.len() - 16 - BITS) / (INPUTS + 1 + BITS);
    let tables = [INPUTS * hidden, hidden, hidden * BITS, BITS].map(|n| {
        let (head, rest) = b.split_at(4 + n);
        b = rest;
        let scale = f32::from_le_bytes(head[..4].try_into().unwrap());
        head[4..].iter().map(|v| *v as i8 as f32 * scale).collect()
    });
    Net { hidden, tables }
});

/// Fingerprints of two different networks cannot be compared: the index says which one made its own.
pub static STAMP: LazyLock<[u8; 4]> = LazyLock::new(|| {
    let mut c = flate2::Crc::new();
    c.update(include_bytes!("../data/look.bin"));
    c.sum().to_le_bytes()
});

pub struct Fingerprint {
    pub bits: [u8; BYTES],
    /// How sure each answer is.
    pub weight: [f32; BITS],
}

/// What the network sees. The lamp is taken out first: haze (each colour's darkest points become black), its
/// colour (each colour's mean becomes 1), its side (the slope of the light). Then the light at each point, and
/// the colour at half the size. The same as `features` in train/look.py.
fn features(img: &Rgb, card: &Quad) -> Vec<f32> {
    const N: usize = W * H;
    let m = Homography::unit_to(card);
    let mut c = [[0.0f32; N]; 3];
    for y in 0..H {
        for x in 0..W {
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = m.map([AREA[0] + (AREA[2] - AREA[0]) * (x as f32 + dx) / W as f32, AREA[1] + (AREA[3] - AREA[1]) * (y as f32 + dy) / H as f32]);
                let v = img.at(p[0] - 0.5, p[1] - 0.5);
                (0..3).for_each(|k| c[k][y * W + x] += v[k] * 0.25);
            }
        }
    }
    for c in &mut c {
        let mut sorted = *c;
        let low = *sorted.select_nth_unstable_by(70, f32::total_cmp).1 * 0.85;
        c.iter_mut().for_each(|v| *v = (*v - low).max(0.0));
        let mean = c.iter().sum::<f32>() / N as f32 + 3.0;
        c.iter_mut().for_each(|v| *v /= mean);
    }
    let mut out = vec![0.0f32; INPUTS];
    let (light, colour) = out.split_at_mut(N);
    // The slope of the light: its best plane, taken off.
    let (mut sum, mut across, mut down, mut across2, mut down2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let place = |i: usize| (((i % W) as f32 - 15.5) / W as f32, ((i / W) as f32 - 21.5) / H as f32);
    for i in 0..N {
        let y = 0.30 * c[0][i] + 0.59 * c[1][i] + 0.11 * c[2][i];
        let l = (y + 0.12).ln();
        light[i] = l;
        let (u, v) = place(i);
        sum += l;
        across += l * u;
        across2 += u * u;
        down += l * v;
        down2 += v * v;
        let at = i / W / 2 * (W / 2) + i % W / 2;
        colour[at] += (c[0][i] - y) * 0.25;
        colour[N / 4 + at] += (c[2][i] - y) * 0.25;
    }
    let (mean, across, down) = (sum / N as f32, across / across2, down / down2);
    let mut square = 0.0;
    for (i, l) in light.iter_mut().enumerate() {
        let (u, v) = place(i);
        *l -= mean + across * u + down * v;
        square += *l * *l;
    }
    let std = (square / N as f32).sqrt() + 0.05;
    light.iter_mut().for_each(|v| *v /= std);
    colour.iter_mut().for_each(|v| *v = v.clamp(-2.0, 2.0));
    out
}

/// One layer: weights by rows of inputs.
pub(crate) fn layer(x: &[f32], weights: &[f32], bias: &[f32], bend: bool) -> Vec<f32> {
    let mut out = bias.to_vec();
    for (v, row) in x.iter().zip(weights.chunks_exact(bias.len())) {
        if *v != 0.0 {
            out.iter_mut().zip(row).for_each(|(o, w)| *o += v * w);
        }
    }
    if bend {
        out.iter_mut().for_each(|v| *v = v.max(0.0));
    }
    out
}

/// The fingerprint of the card with these corners.
pub fn fingerprint(img: &Rgb, card: &Quad) -> Fingerprint {
    NET.answers(&features(img, card))
}

const COVER: &[u8; 8] = b"KHCOVER1";

static COVERED: LazyLock<Net> = LazyLock::new(|| {
    let mut b = include_bytes!("../data/cover.bin").strip_prefix(COVER).expect("the covered cards' network");
    let hidden = (b.len() - 16 - BITS) / (INPUTS + W * H + 1 + BITS);
    let tables = [(INPUTS + W * H) * hidden, hidden, hidden * BITS, BITS].map(|n| {
        let (head, rest) = b.split_at(4 + n);
        b = rest;
        let scale = f32::from_le_bytes(head[..4].try_into().unwrap());
        head[4..].iter().map(|v| *v as i8 as f32 * scale).collect()
    });
    Net { hidden, tables }
});

/// The same answers from what can be seen of a partly covered card: another network (train/cover.py), which also
/// knows which points count. None when hardly anything shows.
pub fn covered(img: &Rgb, card: &Quad, seen: impl Fn(crate::image::Point) -> bool) -> Option<Fingerprint> {
    const N: usize = W * H;
    let m = Homography::unit_to(card);
    let place = |x: f32, y: f32| m.map([AREA[0] + (AREA[2] - AREA[0]) * x / W as f32, AREA[1] + (AREA[3] - AREA[1]) * y / H as f32]);
    let mut c = vec![[0.0f32; 3]; N];
    let mut on = vec![false; N];
    for (i, (c, on)) in c.iter_mut().zip(&mut on).enumerate() {
        let (x, y) = ((i % W) as f32, (i / W) as f32);
        *on = seen(place(x + 0.5, y + 0.5));
        if *on {
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let p = place(x + dx, y + dy);
                let v = img.at(p[0] - 0.5, p[1] - 0.5);
                (0..3).for_each(|k| c[k] += v[k] * 0.25);
            }
        }
    }
    let count = on.iter().filter(|v| **v).count();
    if count < N / 12 {
        return None;
    }
    for k in 0..3 {
        let mut sorted: Vec<f32> = c.iter().zip(&on).filter(|p| *p.1).map(|p| p.0[k]).collect();
        let low = *sorted.select_nth_unstable_by((count * 70 / N).min(count - 1), f32::total_cmp).1 * 0.85;
        c.iter_mut().zip(&on).for_each(|(p, on)| p[k] = if *on { (p[k] - low).max(0.0) } else { 0.0 });
        let mean = c.iter().map(|p| p[k]).sum::<f32>() / count as f32 + 3.0;
        c.iter_mut().for_each(|p| p[k] /= mean);
    }
    let mut x = vec![0.0f32; INPUTS + N];
    let mut sum = 0.0;
    for i in (0..N).filter(|&i| on[i]) {
        let y = 0.30 * c[i][0] + 0.59 * c[i][1] + 0.11 * c[i][2];
        x[i] = (y + 0.12).ln();
        sum += x[i];
        let at = N + i / W / 2 * (W / 2) + i % W / 2;
        x[at] += (c[i][0] - y) * 0.25;
        x[at + N / 4] += (c[i][2] - y) * 0.25;
    }
    let mean = sum / count as f32;
    (0..N).filter(|&i| on[i]).for_each(|i| x[i] -= mean);
    let std = (x[..N].iter().map(|v| v * v).sum::<f32>() / count as f32).sqrt() + 0.05;
    x[..N].iter_mut().for_each(|v| *v /= std);
    x[N..INPUTS].iter_mut().for_each(|v| *v = v.clamp(-2.0, 2.0));
    (0..N).for_each(|i| x[INPUTS + i] = if on[i] { 0.5 } else { -0.5 });
    Some(COVERED.answers(&x))
}

/// Compares one photo with many stored fingerprints: 32 look-ups each.
pub struct Matcher {
    bits: [u8; BYTES],
    tables: Vec<[u16; 256]>,
}

impl Matcher {
    pub fn new(f: &Fingerprint) -> Matcher {
        let scale = 1000.0 / f.weight.iter().sum::<f32>().max(1e-3);
        let tables = (0..BYTES)
            .map(|b| {
                // Each value from the one without its lowest bit.
                let mut sum = [0.0f32; 256];
                for v in 1..256usize {
                    sum[v] = sum[v & (v - 1)] + f.weight[b * 8 + v.trailing_zeros() as usize];
                }
                std::array::from_fn(|v| (sum[(v as u8 ^ f.bits[b]) as usize] * scale).round() as u16)
            })
            .collect();
        Matcher { tables, bits: f.bits }
    }

    pub fn bits(&self) -> &[u8; BYTES] {
        &self.bits
    }

    /// How different: 0 = the same, about 500 = unrelated.
    #[inline]
    pub fn difference(&self, stored: &[u8]) -> u16 {
        self.tables.iter().zip(stored).map(|(t, &b)| t[b as usize]).sum()
    }
}
