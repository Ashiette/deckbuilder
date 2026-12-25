//! Finds every card in a picture, and nothing where there is none: a small network of our own (train/find.py),
//! run by rten. The picture is cut in a grid; each point says whether it shows a card, where that card's four
//! corners are (even hidden under another card, or outside the picture), and how sure of each. Points that
//! agree make one card, so cards lying on each other stay apart. Then a second small network (train/fit.py) looks
//! at each one drawn flat: is it a card at all, is it upside down, how far off is each corner.

use crate::image::{Homography, Point, Quad, Rgb};
use rten::{Model, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::{NdTensor, Tensor};
use std::sync::Arc;

/// The network's picture: this many pixels, whatever its shape, both sides multiples of 32.
const AREA: f32 = 256.0 * 320.0;
const STRIDE: usize = 8;
const UNIT: f32 = 64.0;
const CHANNELS: usize = 14;
/// A point shows a card from here on (logit of a half), and a card needs this mean chance.
const POINT: f32 = 0.0;
const SURE: f32 = 0.6;

/// The second network's drawing of a card, and the margin around the card in it.
const FIT: (usize, usize) = (72, 96);
const MARGIN: (f32, f32) = (0.22, 0.18);
const FIT_SAYS: usize = 14;
/// The most cards looked at in one picture.
const MOST: usize = 40;
/// How sure the second look must be that it is a card.
const CARD: f32 = 0.8;
/// A card of which less than this shows is not there.
const NOTHING: f32 = 0.08;

/// A card found in the picture.
#[derive(Debug, Clone)]
pub struct Spot {
    /// Its corners in the picture's pixels, the card's own top left first; can be outside the picture.
    pub card: Quad,
    pub sure: f32,
    /// How much of it can be seen, 0 to 1.
    pub shows: f32,
    /// How unsure its corners are: of two outlines of the same card, the surer one stays.
    doubt: f32,
}

/// The cards of one picture, and which one lies on which.
pub struct Table {
    pub spots: Vec<Spot>,
    size: (f32, f32),
    /// `above[a * n + b]`: a lies on b.
    above: Vec<bool>,
}

pub struct Finder {
    model: Model,
    fit: Model,
    pool: Arc<ThreadPool>,
}

fn far(a: &Quad, b: &Quad) -> f32 {
    (0..4).map(|i| (a[i][0] - b[i][0]).hypot(a[i][1] - b[i][1])).sum::<f32>() / 4.0
}

/// A card's height.
pub fn tall(q: &Quad) -> f32 {
    ((q[0][0] - q[3][0]).hypot(q[0][1] - q[3][1]) + (q[1][0] - q[2][0]).hypot(q[1][1] - q[2][1])) / 2.0
}

pub fn inside(q: &Quad, p: Point) -> bool {
    let turn = |i: usize| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
    };
    let t: [f32; 4] = std::array::from_fn(turn);
    t.iter().all(|v| *v > 0.0) || t.iter().all(|v| *v < 0.0)
}

impl Finder {
    pub fn new(model: &'static [u8], fit: &'static [u8], threads: usize) -> Result<Finder, String> {
        let load = |m| Model::load_static_slice(m).map_err(|e| e.to_string());
        Ok(Finder { model: load(model)?, fit: load(fit)?, pool: Arc::new(ThreadPool::with_num_threads(threads)) })
    }

    /// The size of the network's picture for one of this size.
    fn size(w: usize, h: usize) -> (usize, usize) {
        let shape = (w as f32 / h as f32).clamp(0.4, 2.5);
        let near = |v: f32| ((v / 32.0).round() as usize).max(4) * 32;
        (near((AREA * shape).sqrt()), near((AREA / shape).sqrt()))
    }

    pub fn cards(&self, img: &Rgb) -> Result<Table, String> {
        let (w, h) = Self::size(img.w, img.h);
        let small = img.resize(w, h);
        // The same as `ready` in train/find.py: even light, blue first.
        let n = (w * h * 3) as f32;
        let mean = small.iter().flatten().sum::<f32>() / n;
        let std = (small.iter().flatten().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n).sqrt();
        let mut x = Vec::with_capacity(w * h * 3);
        for c in [2, 1, 0] {
            x.extend(small.iter().map(|p| (p[c] - mean) / (std + 8.0)));
        }
        let x = NdTensor::from_data([1, 3, h, w], x);
        let out = self.run(&self.model, x)?;
        let (gw, gh) = (w / STRIDE, h / STRIDE);
        if out.len() != gw * gh * CHANNELS {
            return Err("unexpected finder size".into());
        }
        let (sx, sy) = (img.w as f32 / w as f32, img.h as f32 / h as f32);
        let (mut found, whose) = together(&out, gw, gh);
        // Twice: the first time from corners that can be far off.
        for _ in 0..2 {
            self.fit(&small, (w, h), &mut found)?;
        }
        let mut table = alone(found, &whose, gw);
        for s in &mut table.spots {
            s.card = s.card.map(|p| [p[0] * sx, p[1] * sy]);
        }
        table.size = (img.w as f32, img.h as f32);
        table.drop_hidden();
        for i in 0..table.spots.len() {
            table.spots[i].shows = table.shows(i, [0.0, 0.0, 1.0, 1.0]);
        }
        Ok(table)
    }

    fn run(&self, model: &Model, x: NdTensor<f32, 4>) -> Result<Vec<f32>, String> {
        let options = RunOptions::default().with_thread_pool(Some(self.pool.clone()));
        let out: Tensor<f32> = model.run_one(x.view().into(), Some(options)).map_err(|e| e.to_string())?.try_into().map_err(|_| "unexpected finder output")?;
        Ok(out.to_vec())
    }

    /// The second look at each card: better corners, the right way up, and `sure` = the chance it is a card.
    fn fit(&self, img: &[[f32; 3]], (w, h): (usize, usize), found: &mut [Spot]) -> Result<(), String> {
        if found.is_empty() {
            return Ok(());
        }
        let (fw, fh) = FIT;
        let n = fw * fh;
        let mut x = vec![0.0f32; found.len() * 3 * n];
        for (s, x) in found.iter().zip(x.chunks_exact_mut(3 * n)) {
            let m = Homography::unit_to(&s.card);
            for i in 0..n {
                let u = ((i % fw) as f32 + 0.5) / fw as f32 * (1.0 + 2.0 * MARGIN.0) - MARGIN.0;
                let v = ((i / fw) as f32 + 0.5) / fh as f32 * (1.0 + 2.0 * MARGIN.1) - MARGIN.1;
                let p = m.map([u, v]);
                let c = at(img, w, h, [p[0] - 0.5, p[1] - 0.5]);
                (0..3).for_each(|k| x[k * n + i] = c[2 - k]);
            }
            let mean = x.iter().sum::<f32>() / x.len() as f32;
            let std = (x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / x.len() as f32).sqrt() + 8.0;
            x.iter_mut().for_each(|v| *v = (*v - mean) / std);
        }
        let out = self.run(&self.fit, NdTensor::from_data([found.len(), 3, fh, fw], x))?;
        if out.len() != found.len() * FIT_SAYS {
            return Err("unexpected second look".into());
        }
        for (s, o) in found.iter_mut().zip(out.chunks_exact(FIT_SAYS)) {
            let m = Homography::unit_to(&s.card);
            const UNIT_CARD: Quad = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
            let c: Quad = std::array::from_fn(|k| m.map([UNIT_CARD[k][0] + o[2 + 2 * k] * 0.1, UNIT_CARD[k][1] + o[3 + 2 * k] * 0.1]));
            s.card = if o[1] > 0.0 { [c[2], c[3], c[0], c[1]] } else { c };
            s.sure = 1.0 / (1.0 + (-o[0]).exp());
            s.doubt = (10..14).map(|k| o[k].exp()).sum::<f32>() / 4.0;
        }
        Ok(())
    }
}

/// The colour at a point, between its four neighbours; the edge goes on outside.
fn at(img: &[[f32; 3]], w: usize, h: usize, p: Point) -> [f32; 3] {
    let (x, y) = (p[0].clamp(0.0, (w - 1) as f32), p[1].clamp(0.0, (h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (a, b, c, d) = (img[y0 * w + x0], img[y0 * w + x1], img[y1 * w + x0], img[y1 * w + x1]);
    std::array::from_fn(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
}

struct Say {
    card: Quad,
    sure: f32,
    doubt: [f32; 4],
    shows: f32,
}

/// Points that name the same corners become one card. The same as `cards` in train/find.py. Also: which points.
fn together(out: &[f32], gw: usize, gh: usize) -> (Vec<Spot>, Vec<usize>) {
    let n = gw * gh;
    let at = |c: usize, i: usize| out[c * n + i];
    let sigmoid = |v: f32| 1.0 / (1.0 + (-v).exp());
    let mut says: Vec<(usize, Say)> = (0..n)
        .filter(|&i| at(0, i) > POINT)
        .map(|i| {
            let (x, y) = ((i % gw * STRIDE + STRIDE / 2) as f32, (i / gw * STRIDE + STRIDE / 2) as f32);
            let card = std::array::from_fn(|k| [x + at(1 + 2 * k, i) * UNIT, y + at(2 + 2 * k, i) * UNIT]);
            (i, Say { card, sure: sigmoid(at(0, i)), doubt: std::array::from_fn(|k| at(9 + k, i).clamp(-6.0, 3.0).exp()), shows: at(13, i) })
        })
        .collect();
    let doubt = |s: &Say| s.doubt.iter().sum::<f32>() / s.sure;
    says.sort_by(|a, b| doubt(&a.1).total_cmp(&doubt(&b.1)));
    let mut free = vec![true; says.len()];
    let mut spots: Vec<Spot> = Vec::new();
    let mut whose = vec![usize::MAX; n];
    for i in 0..says.len() {
        if !free[i] {
            continue;
        }
        let size = tall(&says[i].1.card);
        let near: Vec<usize> = (i..says.len()).filter(|&j| free[j] && far(&says[j].1.card, &says[i].1.card) < 0.13 * size).collect();
        near.iter().for_each(|&j| free[j] = false);
        let count = near.len() as f32;
        let sure = near.iter().map(|&j| says[j].1.sure).sum::<f32>() / count;
        if near.len() < 2 || sure < SURE {
            continue;
        }
        let card = std::array::from_fn(|k| {
            let (mut sum, mut all) = ([0.0; 2], 0.0);
            for &j in &near {
                let s = &says[j].1;
                let w = 1.0 / (s.doubt[k] * s.doubt[k]);
                sum[0] += s.card[k][0] * w;
                sum[1] += s.card[k][1] * w;
                all += w;
            }
            [sum[0] / all, sum[1] / all]
        });
        near.iter().for_each(|&j| whose[says[j].0] = spots.len());
        spots.push(Spot { card, sure, shows: sigmoid(near.iter().map(|&j| says[j].1.shows).sum::<f32>() / count), doubt: 0.0 });
        // More than any table has: something else is in the picture.
        if spots.len() == MOST {
            break;
        }
    }
    (spots, whose)
}

/// Drops what is not a card, and outlines of a card already there; then which card lies on which.
fn alone(found: Vec<Spot>, whose: &[usize], gw: usize) -> Table {
    let mut order: Vec<usize> = (0..found.len()).filter(|&i| found[i].sure > CARD).collect();
    order.sort_by(|&a, &b| found[a].doubt.total_cmp(&found[b].doubt));
    let mut spots: Vec<Spot> = Vec::new();
    // Where each one went: points of a double belong to the card it doubles.
    let mut went = vec![usize::MAX; found.len()];
    for i in order {
        let c = &found[i].card;
        let same = spots.iter().position(|s| far(&s.card, c).min(far(&s.card, &[c[2], c[3], c[0], c[1]])) < 0.09 * tall(c));
        went[i] = same.unwrap_or(spots.len());
        if same.is_none() {
            spots.push(found[i].clone());
        }
    }
    // Where two cards cross, the one that is seen there is on top.
    let m = spots.len();
    let mut votes = vec![0i32; m * m];
    for (i, &k) in whose.iter().enumerate().filter(|w| *w.1 != usize::MAX && went[*w.1] != usize::MAX) {
        let k = went[k];
        let p = [(i % gw * STRIDE + STRIDE / 2) as f32, (i / gw * STRIDE + STRIDE / 2) as f32];
        for b in (0..m).filter(|&b| b != k && inside(&spots[b].card, p)) {
            votes[k * m + b] += 1;
        }
    }
    let above = (0..m * m).map(|i| votes[i] > votes[i % m * m + i / m]).collect();
    Table { spots, size: (0.0, 0.0), above }
}

impl Table {
    /// Takes out the cards of which nothing shows: such an outline is a guess, not something seen.
    fn drop_hidden(&mut self) {
        loop {
            let shown = |i: usize| self.shows(i, [0.0, 0.0, 1.0, 1.0]);
            let Some((least, _)) = (0..self.spots.len()).map(|i| (i, shown(i))).filter(|s| s.1 < NOTHING).min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
            let m = self.spots.len();
            self.above = (0..m * m).filter(|k| k / m != least && k % m != least).map(|k| self.above[k]).collect();
            self.spots.remove(least);
        }
    }

    /// Can this point of the picture be seen on card `i`: in the picture, and no other card on it.
    pub fn seen(&self, i: usize, p: Point) -> bool {
        let m = self.spots.len();
        p[0] >= 0.0 && p[1] >= 0.0 && p[0] < self.size.0 && p[1] < self.size.1 && !(0..m).any(|o| self.above[o * m + i] && inside(&self.spots[o].card, p))
    }

    /// How much of a part of card `i` (x0, y0, x1, y1 from 0 to 1) can be seen.
    pub fn shows(&self, i: usize, part: [f32; 4]) -> f32 {
        const N: usize = 9;
        let m = Homography::unit_to(&self.spots[i].card);
        let step = |a: f32, b: f32, k: usize| a + (b - a) * (k as f32 + 0.5) / N as f32;
        let seen = (0..N * N).filter(|k| self.seen(i, m.map([step(part[0], part[2], k % N), step(part[1], part[3], k / N)]))).count();
        seen as f32 / (N * N) as f32
    }
}
