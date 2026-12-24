//! Small signs, each found by a small network of our own (train/signs.py) that looks at one place:
//! the star instead of a dot in a foil's collector line since 2015 ("M15 ★ EN"), and the white
//! planeswalker mark of The List's reprints, at the bottom left.

use crate::image::{Quad, Rgb};

/// Where the star or the dot is.
pub const STAR: [f32; 4] = [0.110, 0.9465, 0.152, 0.9735];
/// Where The List's mark is.
pub const MARK: [f32; 4] = [0.018, 0.928, 0.086, 0.978];
const W: usize = 32;
const H: usize = 28;
const HIDDEN: usize = 48;
const MAGIC: &[u8; 8] = b"KHSIGN01";

pub struct Sign {
    area: [f32; 4],
    tables: Vec<Vec<f32>>,
}

impl Sign {
    pub fn read(bytes: &[u8], area: [f32; 4]) -> Result<Sign, String> {
        let mut b = bytes.strip_prefix(MAGIC).ok_or("not a sign's network")?;
        let mut tables = Vec::new();
        for n in [W * H * HIDDEN, HIDDEN, HIDDEN * 3, 3] {
            let (head, rest) = b.split_at_checked(4 + n).ok_or("sign's network cut short")?;
            let scale = f32::from_le_bytes(head[..4].try_into().unwrap());
            tables.push(head[4..].iter().map(|v| *v as i8 as f32 * scale).collect());
            b = rest;
        }
        Ok(Sign { area, tables })
    }

    /// How likely: the sign is there, it is not, it cannot be seen. The corners are never perfect: it is
    /// looked for a little around its place, and every place where something is seen has its say.
    pub fn look(&self, img: &Rgb, card: &Quad) -> [f32; 3] {
        let mut sum = [0.0; 2];
        let mut clear = 0.0f32;
        for dy in [-0.005, 0.0, 0.005] {
            for dx in [-0.007, 0.0, 0.007] {
                let a = self.area;
                let p = self.at(img, card, [a[0] + dx, a[1] + dy, a[2] + dx, a[3] + dy]);
                let near = if dx == 0.0 && dy == 0.0 { 2.0 } else { 1.0 };
                let seen = (p[0] + p[1]).powi(2) * near;
                sum[0] += p[0] * seen;
                sum[1] += p[1] * seen;
                clear = clear.max(p[0] + p[1]);
            }
        }
        let all = (sum[0] + sum[1]).max(1e-6);
        [sum[0] / all * clear, sum[1] / all * clear, 1.0 - clear]
    }

    fn at(&self, img: &Rgb, card: &Quad, area: [f32; 4]) -> [f32; 3] {
        let mut x = img.flatten(card, area, W, H).gray().px;
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        let std = (x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / x.len() as f32).sqrt();
        x.iter_mut().for_each(|v| *v = (*v - mean) / (std + 4.0));
        let t = &self.tables;
        let mut h = t[1].clone();
        for (v, row) in x.iter().zip(t[0].chunks_exact(HIDDEN)) {
            h.iter_mut().zip(row).for_each(|(h, w)| *h += v * w);
        }
        let mut o = [t[3][0], t[3][1], t[3][2]];
        for (v, row) in h.iter().zip(t[2].chunks_exact(3)) {
            o.iter_mut().zip(row).for_each(|(o, w)| *o += v.max(0.0) * w);
        }
        let top = o.iter().copied().fold(f32::MIN, f32::max);
        let e = o.map(|v| (v - top).exp());
        let sum: f32 = e.iter().sum();
        e.map(|v| v / sum)
    }
}
