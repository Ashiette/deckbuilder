//! Reads one line of printed text (PaddleOCR's small English model, run by rten).

use crate::image::{Quad, Rgb};
use rten::{Model, RunOptions, ThreadPool};
use std::sync::Arc;
use rten_tensor::prelude::*;
use rten_tensor::{NdTensor, Tensor};

/// The model's letters, in its order (en_dict.txt), after the "nothing here" class.
const LETTERS: &str = "0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~!\"#$%&'()*+,-./  ";
const HEIGHT: usize = 48;
/// Text drawn this narrow is read as well, in two thirds of the time (measured).
const NARROW: f32 = 0.65;
/// Reading must not take the whole phone.
const THREADS: usize = 2;
const CLASSES: usize = LETTERS.len() + 1;
/// The most one place in the line can count against a word: a scratch does not rule it out.
const FLOOR: f32 = -5.0;

/// A line that was read: its likeliest text, and how likely every letter is at every place.
pub struct Line {
    pub text: String,
    last: Vec<usize>,
    rel: Vec<f32>,
}

impl Line {
    /// How well a word fits somewhere in the line: 0 = it is what was read, each doubtful letter takes
    /// some off. Much better than comparing with the text on a blurred line: "2010" and "2016" can both
    /// be likely, and only the printings that exist are asked about.
    pub fn fits(&self, word: &str) -> f32 {
        let w: Vec<usize> = word.bytes().filter_map(|b| LETTERS.bytes().position(|l| l == b)).map(|i| i + 1).collect();
        let steps = self.last.len();
        if w.is_empty() || steps < w.len() {
            return FLOOR * 2.0;
        }
        let digit = |c: usize| (1..=10).contains(&c);
        // before[j]: best score with the first j letters placed, now on letter j (on) or on a gap after it (gap).
        let none = f32::NEG_INFINITY;
        let (mut on, mut gap) = (vec![none; w.len()], vec![none; w.len()]);
        let mut best = none;
        // The last letter read before this place, to refuse "60" inside "160".
        let mut before = 0;
        for t in 0..steps {
            let r = &self.rel[t * CLASSES..(t + 1) * CLASSES];
            for j in (0..w.len()).rev() {
                let from = if j == 0 {
                    if digit(w[0]) && digit(before) && before != w[0] { -3.0 } else { 0.0 }
                } else {
                    let straight = if w[j] != w[j - 1] { on[j - 1] } else { none };
                    straight.max(gap[j - 1])
                };
                let stay = (gap[j].max(on[j])) + r[0];
                on[j] = on[j].max(from) + r[w[j]];
                gap[j] = stay;
            }
            best = best.max(on[w.len() - 1]);
            if self.last[t] != 0 {
                before = self.last[t];
            }
        }
        best.max(FLOOR * 2.0)
    }
}

pub struct Reader {
    model: Model,
    pool: Arc<ThreadPool>,
}

impl Reader {
    pub fn new(model: &'static [u8]) -> Result<Reader, String> {
        Ok(Reader { model: Model::load_static_slice(model).map_err(|e| e.to_string())?, pool: Arc::new(ThreadPool::with_num_threads(THREADS)) })
    }

    pub fn threads(&mut self, n: usize) {
        self.pool = Arc::new(ThreadPool::with_num_threads(n));
    }

    /// The text of a strip holding one line.
    pub fn read(&self, strip: &Rgb) -> Result<Line, String> {
        let (w, h) = (strip.w, strip.h);
        let mut input = NdTensor::<f32, 4>::zeros([1, 3, h, w]);
        for y in 0..h {
            for x in 0..w {
                let p = strip.px[y * w + x];
                for c in 0..3 {
                    input[[0, c, y, x]] = p[2 - c] as f32 / 127.5 - 1.0;
                }
            }
        }
        let out: Tensor<f32> = self.model.run_one(input.view().into(), Some(RunOptions::default().with_thread_pool(Some(self.pool.clone())))).map_err(|e| e.to_string())?.try_into().map_err(|_| "unexpected model output")?;
        let out = out.view();
        let out = out.try_slice([0]).map_err(|e| e.to_string())?;
        let (steps, classes) = (out.size(0), out.size(1));
        let data = out.to_vec();
        let mut line = Line { text: String::new(), last: Vec::new(), rel: vec![0.0; steps * CLASSES] };
        let mut last = 0;
        for t in 0..steps {
            let row = &data[t * classes..(t + 1) * classes];
            let (best, p) = row.iter().enumerate().fold((0, f32::MIN), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
            if best != 0 && best != last {
                if let Some(c) = LETTERS.as_bytes().get(best - 1) {
                    line.text.push(*c as char);
                }
            }
            last = best;
            line.last.push(best);
            for (r, v) in line.rel[t * CLASSES..].iter_mut().zip(row) {
                *r = (v.max(1e-6) / p.max(1e-6)).ln().max(FLOOR);
            }
        }
        line.text = line.text.trim().to_string();
        Ok(line)
    }

    /// Reads the lines of text in a part of the card (0 to 1), top to bottom.
    /// `tall`: about how high a line is, as a part of the card's height.
    pub fn read_lines(&self, img: &Rgb, card: &Quad, part: [f32; 4], tall: f32, most: usize) -> Vec<Line> {
        self.lines(img, card, part, tall, most).into_iter().filter_map(|l| self.read_line(img, card, part, l)).collect()
    }

    /// Where the lines are, top to bottom.
    pub fn lines(&self, img: &Rgb, card: &Quad, part: [f32; 4], tall: f32, most: usize) -> Vec<(f32, f32)> {
        lines(img, card, part, tall, most)
    }

    pub fn read_line(&self, img: &Rgb, card: &Quad, part: [f32; 4], (a, b): (f32, f32)) -> Option<Line> {
        let (left, right) = ends(img, card, [part[0], a, part[2], b]);
        self.read(&strip(img, card, [left, a, right, b])).ok()
    }
}

/// A line of text drawn flat at the model's height, a little narrowed.
pub fn strip(img: &Rgb, card: &Quad, part: [f32; 4]) -> Rgb {
    let w = NARROW * HEIGHT as f32 * (part[2] - part[0]) * 63.0 / ((part[3] - part[1]) * 88.0);
    img.flatten(card, part, ((w / 8.0).round() as usize * 8).clamp(48, 1040), HEIGHT)
}

/// Where the text of a strip begins and ends: empty ends take as long to read as the rest.
fn ends(img: &Rgb, card: &Quad, part: [f32; 4]) -> (f32, f32) {
    let wide = part[2] - part[0];
    let w = (wide * 400.0) as usize;
    let g = img.flatten(card, part, w, 20).gray();
    let busy: Vec<f32> = (0..w - 1).map(|x| (5..15).map(|y| (g.px[y * w + x + 1] - g.px[y * w + x]).abs()).sum()).collect();
    let mut sorted = busy.clone();
    sorted.sort_by(f32::total_cmp);
    let (low, high) = (sorted[w / 10], sorted[w * 9 / 10]);
    // Too even to tell (blur, noise, a patterned border): all of it.
    if high < low * 2.5 + 8.0 {
        return (part[0], part[2]);
    }
    let limit = low + (high - low) * 0.3;
    // A lone scratch is not text: there must be more just after.
    let text = |x: usize| busy[x] > limit && busy[x.saturating_sub(12)..(x + 13).min(w - 1)].iter().filter(|v| **v > limit).count() >= 4;
    let first = (0..w - 1).find(|&x| text(x)).unwrap_or(0);
    let last = (0..w - 1).rev().find(|&x| text(x)).unwrap_or(w - 1);
    let at = |x: f32| part[0] + wide * x / w as f32;
    (at(first as f32 - 6.0).max(part[0]), at(last as f32 + 8.0).min(part[2]))
}

/// Where the lines are: the rows with the most small changes of light, `tall` high.
fn lines(img: &Rgb, card: &Quad, part: [f32; 4], tall: f32, most: usize) -> Vec<(f32, f32)> {
    let unit = tall / 14.0;
    let h = ((part[3] - part[1]) / unit) as usize;
    let g = img.flatten(card, part, 220, h).gray();
    let busy: Vec<f32> = (0..h)
        .map(|y| {
            let r = &g.px[y * g.w..(y + 1) * g.w];
            let mut d: Vec<f32> = r.windows(2).map(|p| (p[1] - p[0]).abs()).collect();
            // The busiest fifth of the row: a short text counts as much as a long one.
            d.sort_by(|a, b| b.total_cmp(a));
            d[..g.w / 5].iter().sum()
        })
        .collect();
    let band = 12;
    if h <= band {
        return vec![(part[1], part[3])];
    }
    let mut at: Vec<(f32, usize)> = (0..=h - band).map(|y| (busy[y..y + band].iter().sum(), y)).collect();
    at.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<usize> = Vec::new();
    for (_, y) in at {
        if out.iter().all(|o| o.abs_diff(y) >= band + 1) {
            out.push(y);
            if out.len() == most {
                break;
            }
        }
    }
    out.sort();
    out.into_iter().map(|y| (part[1] + (y as f32 - 3.0) * unit, part[1] + ((y + band) as f32 + 3.0) * unit)).collect()
}
