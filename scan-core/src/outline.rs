//! Finds where the card is in the picture. The camera screen shows a frame to put the card in, so each
//! edge is looked for near its expected place: the straight lines where light changes most. A card
//! has several (its edge, its border, the art), so the likeliest outlines are all returned and the
//! fingerprint decides: only the true one looks like a known card.

use crate::image::{Gray, Homography, Point, Quad};

/// Width over height of a card (63 × 88 mm).
const ASPECT: f32 = 63.0 / 88.0;
/// Rows the picture is worked on with.
pub const WORK: usize = 360;
const LINES: usize = 6;

/// How much light changes across (gx) and down (gy), softened and capped so glare does not win.
fn slopes(g: &Gray) -> (Vec<f32>, Vec<f32>) {
    let (w, h) = (g.w, g.h);
    let mut b = g.px.clone();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let mut s = 0.0;
            for (j, wj) in [(y - 1, 1.0), (y, 2.0), (y + 1, 1.0)] {
                s += wj * (g.px[j * w + x - 1] + 2.0 * g.px[j * w + x] + g.px[j * w + x + 1]);
            }
            b[y * w + x] = s / 16.0;
        }
    }
    let mut gx = vec![0.0; w * h];
    let mut gy = vec![0.0; w * h];
    let cap = |v: f32| v.clamp(-22.0, 22.0);
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            gx[y * w + x] = cap(b[y * w + x + 1] - b[y * w + x - 1]);
            gy[y * w + x] = cap(b[(y + 1) * w + x] - b[(y - 1) * w + x]);
        }
    }
    (gx, gy)
}

/// An edge: where it crosses the two ends of its side, and how strong it is.
#[derive(Clone, Copy)]
struct Line {
    a: Point,
    b: Point,
    score: f32,
}

/// The strongest lines near one side. `at(across, along)` reads the slope map.
fn side(at: impl Fn(f32, f32) -> f32, middle: f32, from: f32, to: f32, reach: f32, lean: f32, limit: f32, upright: bool) -> Vec<Line> {
    const S: usize = 48;
    let lo = (middle - reach).max(1.0) as i32;
    let hi = (middle + reach).min(limit - 2.0) as i32;
    let mut all: Vec<(i32, i32, f32)> = Vec::new();
    for a in lo..=hi {
        for b in lo.max(a - lean as i32)..=hi.min(a + lean as i32) {
            let (mut signed, mut size) = (0.0, 0.0);
            for i in 0..S {
                let t = 0.05 + 0.9 * i as f32 / (S - 1) as f32;
                let v = at(a as f32 + (b - a) as f32 * t, from + (to - from) * t);
                signed += v;
                size += v.abs();
            }
            all.push((a, b, f32::max(signed.abs(), size * 0.75) / S as f32));
        }
    }
    all.sort_by(|x, y| y.2.total_cmp(&x.2));
    let mut out: Vec<(i32, i32, f32)> = Vec::new();
    for l in all {
        if out.iter().all(|o| (o.0 - l.0).abs() + (o.1 - l.1).abs() >= 5) {
            out.push(l);
            if out.len() == LINES {
                break;
            }
        }
    }
    let p = |across: i32, along: f32| if upright { [across as f32 + 0.5, along] } else { [along, across as f32 + 0.5] };
    out.into_iter().map(|(a, b, score)| Line { a: p(a, from), b: p(b, to), score }).collect()
}

fn cross(l: &Line, m: &Line) -> Point {
    let (d1, d2) = ([l.b[0] - l.a[0], l.b[1] - l.a[1]], [m.b[0] - m.a[0], m.b[1] - m.a[1]]);
    let det = d1[0] * d2[1] - d1[1] * d2[0];
    let t = ((m.a[0] - l.a[0]) * d2[1] - (m.a[1] - l.a[1]) * d2[0]) / det;
    [l.a[0] + d1[0] * t, l.a[1] + d1[1] * t]
}

fn dist(a: Point, b: Point) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The outlines worth trying, likeliest first, in the coordinates of `g` (already shrunk to WORK rows).
/// `guide` is where the card is expected (x0, y0, x1, y1 from 0 to 1).
pub fn outlines(g: &Gray, guide: [f32; 4], most: usize) -> Vec<Quad> {
    let (gx, gy) = slopes(g);
    let (w, h) = (g.w, g.h);
    let (wf, hf) = (w as f32, h as f32);
    let [x0, y0, x1, y1] = [guide[0] * wf, guide[1] * hf, guide[2] * wf, guide[3] * hf];
    let cw = x1 - x0;
    let look = |map: &[f32], x: f32, y: f32| map[(y as usize).min(h - 1) * w + (x as usize).min(w - 1)];
    let (reach, lean) = (cw * 0.17, cw * 0.12);
    let upright = |x: f32| side(|a, t| look(&gx, a, t), x, y0, y1, reach, lean, wf, true);
    let level = |y: f32| side(|a, t| look(&gy, t, a), y, x0, x1, reach, lean, hf, false);
    let (left, right, top, bottom) = (upright(x0), upright(x1), level(y0), level(y1));
    let mut found: Vec<(f32, Quad)> = Vec::new();
    for l in &left {
        for r in &right {
            for t in &top {
                for b in &bottom {
                    let q = [cross(l, t), cross(r, t), cross(r, b), cross(l, b)];
                    let (wt, wb, hl, hr) = (dist(q[0], q[1]), dist(q[3], q[2]), dist(q[0], q[3]), dist(q[1], q[2]));
                    let aspect = ((wt + wb) / (hl + hr) / ASPECT).ln().abs();
                    let bend = (wt / wb).ln().abs() + (hl / hr).ln().abs();
                    if !(aspect < 0.12 && bend < 0.25) {
                        continue;
                    }
                    let edges = l.score + r.score + t.score + b.score;
                    found.push((edges * (1.0 - 2.5 * aspect - 0.8 * bend) * ((wt + wb) / (2.0 * cw)).powf(0.7), q));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let near = |a: &Quad, b: &Quad| (0..4).map(|i| dist(a[i], b[i])).sum::<f32>() < 9.0;
    let mut out: Vec<Quad> = Vec::new();
    for (_, q) in &found {
        if out.iter().all(|o| !near(o, q)) {
            out.push(*q);
            if out.len() == most {
                break;
            }
        }
    }
    // A dark border on a dark table: the line found is the frame inside it. Also try with the border.
    for q in out.clone().iter().take(5) {
        let m = Homography::unit_to(q);
        let e = [m.map([-0.045, -0.031]), m.map([1.045, -0.031]), m.map([1.045, 1.036]), m.map([-0.045, 1.036])];
        if out.iter().all(|o| !near(o, &e)) {
            out.push(e);
        }
    }
    // Nothing clear: trust the frame on the screen.
    out.push([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
    out
}

/// Outlines anywhere in the picture, tilted up to 35 degrees or seen from the side: slower than `outlines`,
/// for when the card is not well in the frame. Straight lines are found by vote (Hough), then the
/// four-sided shapes whose sides are drawn from end to end come first.
pub fn tilted(g: &Gray, most: usize) -> Vec<Quad> {
    const TILT: i32 = 24; // steps of 1.5 degrees each way
    const KEEP: usize = 14;
    let (gx, gy) = slopes(g);
    let (w, h) = (g.w, g.h);
    let (wf, hf) = (w as f32, h as f32);
    let far = (wf + hf) as i32;
    let turn = |k: i32| ((k - TILT) as f32 * 1.5_f32.to_radians()).sin_cos();
    let turns: Vec<(f32, f32)> = (0..=2 * TILT).map(turn).collect();
    // A line's angle and distance from the corner, for lines nearly upright and lines nearly level.
    let lines = |upright: bool| -> Vec<(f32, f32, f32)> {
        let wide = far as usize + 1;
        let mut votes = vec![0.0f32; turns.len() * wide];
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let (dx, dy) = (gx[y * w + x], gy[y * w + x]);
                let (across, along) = if upright { (dx, dy) } else { (dy, -dx) };
                let size = across.hypot(along);
                if size < 5.0 || across.abs() < along.abs() * 0.8 {
                    continue;
                }
                let k = ((along / across).atan().to_degrees() / 1.5).round() as i32 + TILT;
                let (a, b) = if upright { (x as f32, y as f32) } else { (y as f32, -(x as f32)) };
                for k in (k - 2).max(0)..=(k + 2).min(2 * TILT) {
                    let (sin, cos) = turns[k as usize];
                    let d = ((a * cos + b * sin + far as f32) / 2.0) as usize;
                    votes[k as usize * wide + d.min(wide - 1)] += size.min(16.0);
                }
            }
        }
        let mut at: Vec<usize> = (0..votes.len()).filter(|&i| votes[i] > 150.0).collect();
        at.sort_by(|&a, &b| votes[b].total_cmp(&votes[a]));
        let mut out: Vec<(f32, f32, f32)> = Vec::new();
        let mut cells: Vec<(i32, i32)> = Vec::new();
        for i in at {
            let c = ((i / wide) as i32, (i % wide) as i32);
            // The same line under a slightly different angle crosses the picture's middle at the same place.
            let middle = |c: (i32, i32)| {
                let (sin, cos) = turns[c.0 as usize];
                let mid = if upright { hf / 2.0 } else { -wf / 2.0 };
                (c.1 as f32 * 2.0 - far as f32 - mid * sin) / cos
            };
            if cells.iter().any(|o| (o.0 - c.0).abs() <= 5 && (middle(*o) - middle(c)).abs() < 5.0) {
                continue;
            }
            cells.push(c);
            let (sin, cos) = turns[c.0 as usize];
            let d = c.1 as f32 * 2.0 + 1.0 - far as f32;
            // a cos + b sin = d, back to x and y.
            out.push(if upright { (cos, sin, d) } else { (-sin, cos, d) });
            if out.len() == KEEP {
                break;
            }
        }
        out
    };
    let (ups, levels) = (lines(true), lines(false));
    let meet = |l: &(f32, f32, f32), m: &(f32, f32, f32)| -> Point {
        let det = l.0 * m.1 - m.0 * l.1;
        [(l.2 * m.1 - m.2 * l.1) / det, (l.0 * m.2 - m.0 * l.2) / det]
    };
    // How much of a side is drawn: the slope across it, at points from end to end.
    let drawn = |a: Point, b: Point| -> f32 {
        const S: usize = 28;
        let len = dist(a, b).max(1.0);
        let (nx, ny) = ((b[1] - a[1]) / len, (a[0] - b[0]) / len);
        let mut sum = 0.0;
        for i in 0..S {
            let t = 0.06 + 0.88 * i as f32 / (S - 1) as f32;
            let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
            let mut v = 0.0f32;
            for o in [-1.5, 0.0, 1.5] {
                let (x, y) = (x + nx * o, y + ny * o);
                if x >= 0.0 && y >= 0.0 && x < wf && y < hf {
                    let i = y as usize * w + x as usize;
                    v = v.max((gx[i] * nx + gy[i] * ny).abs());
                }
            }
            sum += v.min(9.0) / 9.0;
        }
        sum / S as f32
    };
    let mut found: Vec<(f32, Quad)> = Vec::new();
    for (i, l) in ups.iter().enumerate() {
        for r in &ups[i + 1..] {
            for (j, t) in levels.iter().enumerate() {
                for b in &levels[j + 1..] {
                    let mut q = [meet(l, t), meet(r, t), meet(r, b), meet(l, b)];
                    if q[0][0] > q[1][0] {
                        q = [q[1], q[0], q[3], q[2]];
                    }
                    if q[0][1] > q[3][1] {
                        q = [q[3], q[2], q[1], q[0]];
                    }
                    let out = |p: &Point| p[0] < -0.12 * wf || p[1] < -0.12 * hf || p[0] > 1.12 * wf || p[1] > 1.12 * hf;
                    if q.iter().any(out) || q[3][0] > q[2][0] || q[1][1] > q[2][1] {
                        continue;
                    }
                    let (wt, wb, hl, hr) = (dist(q[0], q[1]), dist(q[3], q[2]), dist(q[0], q[3]), dist(q[1], q[2]));
                    let aspect = ((wt + wb) / (hl + hr) / ASPECT).ln();
                    let bend = (wt / wb).ln().abs() + (hl / hr).ln().abs();
                    // Seen from above or below, a card looks shorter, and its sides are not parallel.
                    if !(-0.16..0.42).contains(&aspect) || bend > 0.55 || (hl + hr) < 0.7 * hf || aspect.abs() > 0.14 + bend {
                        continue;
                    }
                    let s = [drawn(q[0], q[1]), drawn(q[1], q[2]), drawn(q[2], q[3]), drawn(q[3], q[0])];
                    let least = s.iter().copied().fold(1.0, f32::min);
                    let score = s.iter().sum::<f32>() / 4.0 + 0.5 * least - 0.5 * aspect.abs() - 0.25 * bend + 0.25 * (hl + hr) / hf;
                    found.push((score, q));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let near = |a: &Quad, b: &Quad| (0..4).map(|i| dist(a[i], b[i])).sum::<f32>() < 12.0;
    let mut out: Vec<Quad> = Vec::new();
    for (_, q) in &found {
        if out.iter().all(|o| !near(o, q)) {
            out.push(*q);
            if out.len() == most {
                break;
            }
        }
    }
    for q in out.clone().iter().take(6) {
        let m = Homography::unit_to(q);
        let e = [m.map([-0.045, -0.031]), m.map([1.045, -0.031]), m.map([1.045, 1.036]), m.map([-0.045, 1.036])];
        if out.iter().all(|o| !near(o, &e)) {
            out.push(e);
        }
    }
    out
}
