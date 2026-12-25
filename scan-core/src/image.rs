//! Pictures: decoding, shrinking, and flattening a card seen at an angle.

/// An RGB picture, values 0 to 255.
#[derive(Clone)]
pub struct Rgb {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 3]>,
}

/// A grey picture, values 0 to 255.
#[derive(Clone)]
pub struct Gray {
    pub w: usize,
    pub h: usize,
    pub px: Vec<f32>,
}

pub type Point = [f32; 2];
/// The corners of a card: top left, top right, bottom right, bottom left (as printed).
pub type Quad = [Point; 4];

impl Rgb {
    pub fn from_jpeg(bytes: &[u8]) -> Result<Rgb, String> {
        let mut d = jpeg_decoder::Decoder::new(bytes);
        let px = d.decode().map_err(|e| e.to_string())?;
        let info = d.info().ok_or("empty picture")?;
        let px = match info.pixel_format {
            jpeg_decoder::PixelFormat::RGB24 => px.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
            jpeg_decoder::PixelFormat::L8 => px.iter().map(|&v| [v, v, v]).collect(),
            f => return Err(format!("unexpected picture format {f:?}")),
        };
        Ok(Rgb { w: info.width as usize, h: info.height as usize, px })
    }

    pub fn gray(&self) -> Gray {
        let px = self.px.iter().map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32).collect();
        Gray { w: self.w, h: self.h, px }
    }

    pub fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let x = x.clamp(0.0, (self.w - 1) as f32);
        let y = y.clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        std::array::from_fn(|i| {
            (a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx) * (1.0 - fy) + (c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx) * fy
        })
    }

    /// Shrunk by averaging, to about `h` pixels high (never enlarged).
    pub fn shrink(&self, h: usize) -> Rgb {
        if h >= self.h {
            return self.clone();
        }
        let w = (self.w * h).div_ceil(self.h).max(1);
        let columns: Vec<(usize, usize)> = (0..w).map(|x| (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1))).collect();
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
            for &(x0, x1) in &columns {
                let mut s = [0u32; 3];
                for r in y0..y1 {
                    for p in &self.px[r * self.w + x0..r * self.w + x1] {
                        (0..3).for_each(|k| s[k] += p[k] as u32);
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                px.push(s.map(|v| ((v + n / 2) / n) as u8));
            }
        }
        Rgb { w, h, px }
    }

    /// Exactly `w` by `h` pixels, each the mean of the part of the picture it stands for.
    pub fn resize(&self, w: usize, h: usize) -> Vec<[f32; 3]> {
        if self.w < w || self.h < h {
            let (kx, ky) = (self.w as f32 / w as f32, self.h as f32 / h as f32);
            return (0..w * h).map(|i| self.at(((i % w) as f32 + 0.5) * kx - 0.5, ((i / w) as f32 + 0.5) * ky - 0.5)).collect();
        }
        let small = |x: usize, n: usize, of: usize| (x * of / n, ((x + 1) * of).div_ceil(n));
        let columns: Vec<(usize, usize)> = (0..w).map(|x| small(x, w, self.w)).collect();
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h {
            let (y0, y1) = small(y, h, self.h);
            for &(x0, x1) in &columns {
                let mut s = [0u32; 3];
                for r in y0..y1 {
                    for p in &self.px[r * self.w + x0..r * self.w + x1] {
                        (0..3).for_each(|k| s[k] += p[k] as u32);
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as f32;
                out.push(s.map(|v| v as f32 / n));
            }
        }
        out
    }

    /// A part of the card (x0, y0, x1, y1 from 0 to 1) drawn flat, `w` by `h`.
    pub fn flatten(&self, card: &Quad, part: [f32; 4], w: usize, h: usize) -> Rgb {
        let m = Homography::unit_to(card);
        // Several samples per pixel when the picture is bigger than what is drawn.
        let size = |a: Point, b: Point| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let over = |len: f32, n: usize| ((len / n as f32).round() as usize).clamp(1, 4);
        let sx = over(size(card[0], card[1]) * (part[2] - part[0]), w);
        let sy = over(size(card[0], card[3]) * (part[3] - part[1]), h);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0.0f32; 3];
                for j in 0..sy {
                    for i in 0..sx {
                        let u = part[0] + (part[2] - part[0]) * (x as f32 + (i as f32 + 0.5) / sx as f32) / w as f32;
                        let v = part[1] + (part[3] - part[1]) * (y as f32 + (j as f32 + 0.5) / sy as f32) / h as f32;
                        let p = m.map([u, v]);
                        let c = self.at(p[0] - 0.5, p[1] - 0.5);
                        for k in 0..3 {
                            sum[k] += c[k];
                        }
                    }
                }
                px.push(sum.map(|v| (v / (sx * sy) as f32 + 0.5) as u8));
            }
        }
        Rgb { w, h, px }
    }
}

impl Gray {
    /// Shrunk by averaging, to about `h` pixels high (never enlarged).
    pub fn shrink(&self, h: usize) -> Gray {
        if h >= self.h {
            return self.clone();
        }
        let w = (self.w * h).div_ceil(self.h).max(1);
        let mut px = vec![0.0; w * h];
        for y in 0..h {
            let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
            for x in 0..w {
                let (x0, x1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1));
                let mut s = 0.0;
                for r in y0..y1 {
                    s += self.px[r * self.w + x0..r * self.w + x1].iter().sum::<f32>();
                }
                px[y * w + x] = s / ((y1 - y0) * (x1 - x0)) as f32;
            }
        }
        Gray { w, h, px }
    }

    /// The same picture as if the light was even: each point against its surroundings, so an edge in a dark
    /// corner or in a shadow is as clear as one in full light.
    pub fn even(&self) -> Gray {
        let (w, h) = (self.w, self.h);
        // Sums from the top left corner: the mean of any square in four look-ups.
        let mut sum = vec![0.0f64; (w + 1) * (h + 1)];
        let mut square = sum.clone();
        for y in 0..h {
            let (mut row, mut row2) = (0.0f64, 0.0f64);
            for x in 0..w {
                let v = self.px[y * w + x] as f64;
                row += v;
                row2 += v * v;
                sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
                square[(y + 1) * (w + 1) + x + 1] = square[y * (w + 1) + x + 1] + row2;
            }
        }
        let r = h / 9;
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            let (y0, y1) = (y.saturating_sub(r), (y + r).min(h));
            for x in 0..w {
                let (x0, x1) = (x.saturating_sub(r), (x + r).min(w));
                let n = ((y1 - y0) * (x1 - x0)) as f64;
                let of = |s: &[f64]| (s[y1 * (w + 1) + x1] + s[y0 * (w + 1) + x0] - s[y0 * (w + 1) + x1] - s[y1 * (w + 1) + x0]) / n;
                let (mean, square) = (of(&sum), of(&square));
                let spread = (square - mean * mean).max(0.0).sqrt() as f32;
                px.push(128.0 + (self.px[y * w + x] - mean as f32) * 45.0 / (spread + 5.0));
            }
        }
        Gray { w, h, px }
    }

    pub fn at(&self, x: f32, y: f32) -> f32 {
        let x = x.clamp(0.0, (self.w - 1) as f32);
        let y = y.clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let p = |x: usize, y: usize| self.px[y * self.w + x];
        (p(x0, y0) * (1.0 - fx) + p(x1, y0) * fx) * (1.0 - fy) + (p(x0, y1) * (1.0 - fx) + p(x1, y1) * fx) * fy
    }
}

/// The projection that sends the flat card (0..1, 0..1) onto its corners in a picture.
pub struct Homography([f32; 8]);

impl Homography {
    pub fn unit_to(q: &Quad) -> Homography {
        let [p0, p1, p2, p3] = *q;
        let (sx, sy) = (p0[0] - p1[0] + p2[0] - p3[0], p0[1] - p1[1] + p2[1] - p3[1]);
        let (dx1, dy1, dx2, dy2) = (p1[0] - p2[0], p1[1] - p2[1], p3[0] - p2[0], p3[1] - p2[1]);
        let det = dx1 * dy2 - dx2 * dy1;
        let (g, h) = if det.abs() < 1e-6 { (0.0, 0.0) } else { ((sx * dy2 - dx2 * sy) / det, (dx1 * sy - sx * dy1) / det) };
        Homography([
            p1[0] - p0[0] + g * p1[0],
            p3[0] - p0[0] + h * p3[0],
            p0[0],
            p1[1] - p0[1] + g * p1[1],
            p3[1] - p0[1] + h * p3[1],
            p0[1],
            g,
            h,
        ])
    }

    pub fn map(&self, p: Point) -> Point {
        let m = &self.0;
        let d = m[6] * p[0] + m[7] * p[1] + 1.0;
        [(m[0] * p[0] + m[1] * p[1] + m[2]) / d, (m[3] * p[0] + m[4] * p[1] + m[5]) / d]
    }
}

/// The corners of a whole picture.
pub fn whole(w: usize, h: usize) -> Quad {
    let (w, h) = (w as f32, h as f32);
    [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}
