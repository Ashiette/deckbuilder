//! Places the card's four sides exactly. The small print is a millimetre high: with corners a little off
//! it is read beside its place. Four small networks of our own (train/sides.py) each look at a strip along
//! one side, drawn flat, and say how far off the side is at both ends.

use crate::image::{Gray, Homography, Point, Quad};

const ACROSS: usize = 40;
const ALONG: usize = 24;
const HIDDEN: usize = 96;
const SECOND: usize = 32;
/// How far a strip goes outside and inside the card (parts of its width), and past its ends.
const OUT: f32 = 0.065;
const IN: f32 = 0.105;
const OVER: f32 = 0.03;
/// Distances up and down, as parts of the height, are this much smaller.
const TALL: f32 = 88.0 / 63.0;
const MAGIC: &[u8; 8] = b"KHSIDE01";

pub struct Sides(Vec<Vec<Vec<f32>>>);

/// A point of the card: `d` inside the side (parts of the width), `t` along it.
fn place(side: usize, d: f32, t: f32) -> Point {
    match side {
        0 => [d, t],
        1 => [1.0 - d, t],
        2 => [t, d / TALL],
        _ => [t, 1.0 - d / TALL],
    }
}

fn layer(x: &[f32], weights: &[f32], bias: &[f32], bend: bool) -> Vec<f32> {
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

impl Sides {
    pub fn read(bytes: &[u8]) -> Result<Sides, String> {
        let mut b = bytes.strip_prefix(MAGIC).ok_or("not the sides' networks")?;
        let mut nets = Vec::new();
        for _ in 0..4 {
            let mut net = Vec::new();
            for n in [ACROSS * ALONG * HIDDEN, HIDDEN, HIDDEN * SECOND, SECOND, SECOND * 2, 2] {
                let (head, rest) = b.split_at_checked(4 + n).ok_or("the sides' networks are cut short")?;
                let scale = f32::from_le_bytes(head[..4].try_into().unwrap());
                net.push(head[4..].iter().map(|v| *v as i8 as f32 * scale).collect());
                b = rest;
            }
            nets.push(net);
        }
        Ok(Sides(nets))
    }

    /// Better corners than these, which are off by a few hundredths of the card at most.
    pub fn better(&self, img: &Gray, card: &Quad) -> Quad {
        const S: usize = 2;
        let m = Homography::unit_to(card);
        // Each side as a line through two points of the card.
        let ends: [[Point; 2]; 4] = std::array::from_fn(|side| {
            let mut x = Vec::with_capacity(ACROSS * ALONG);
            for t in 0..ALONG {
                for a in 0..ACROSS {
                    let mut sum = 0.0;
                    for j in 0..S {
                        for i in 0..S {
                            let d = -OUT + (OUT + IN) * (a as f32 + (i as f32 + 0.5) / S as f32) / ACROSS as f32;
                            let t = -OVER + (1.0 + 2.0 * OVER) * (t as f32 + (j as f32 + 0.5) / S as f32) / ALONG as f32;
                            let p = m.map(place(side, d, t));
                            sum += img.at(p[0] - 0.5, p[1] - 0.5);
                        }
                    }
                    x.push(sum / (S * S) as f32);
                }
            }
            let mean = x.iter().sum::<f32>() / x.len() as f32;
            let std = (x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / x.len() as f32).sqrt();
            x.iter_mut().for_each(|v| *v = (*v - mean) / (std + 4.0));
            let n = &self.0[side];
            let o = layer(&layer(&layer(&x, &n[0], &n[1], true), &n[2], &n[3], true), &n[4], &n[5], false);
            [place(side, o[0] / 100.0, 0.0), place(side, o[1] / 100.0, 1.0)]
        });
        let meet = |l: [Point; 2], k: [Point; 2]| -> Point {
            let (d1, d2) = ([l[1][0] - l[0][0], l[1][1] - l[0][1]], [k[1][0] - k[0][0], k[1][1] - k[0][1]]);
            let det = d1[0] * d2[1] - d1[1] * d2[0];
            let t = ((k[0][0] - l[0][0]) * d2[1] - (k[0][1] - l[0][1]) * d2[0]) / det;
            [l[0][0] + d1[0] * t, l[0][1] + d1[1] * t]
        };
        [(0, 2), (1, 2), (1, 3), (0, 3)].map(|(a, b)| m.map(meet(ends[a], ends[b])))
    }
}
