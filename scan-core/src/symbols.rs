//! The set symbol, right of the type line: many printings share everything else. Each set's symbol was
//! averaged from Scryfall's scans (build-symbols) as a small map of its edges, so that its colour (the
//! rarity) and the card's colour do not count.

use crate::image::{Quad, Rgb};
use crate::index::Index;
use crate::text::printed_set;
use std::collections::HashMap;

const W: usize = 40;
const H: usize = 18;
/// Where symbols are, on every frame.
const AREA: [f32; 4] = [0.80, 0.553, 0.95, 0.607];
/// How far the symbol may be from its place, in points of the map.
const PAD: usize = 4;
const MAGIC: &[u8; 8] = b"KHSYMB01";
/// Core sets up to Fifth Edition and the first decks have no symbol at all.
const NONE: [&str; 13] = ["LEA", "LEB", "2ED", "3ED", "4ED", "5ED", "SUM", "FBB", "4BB", "CED", "CEI", "RQS", "ITP"];

pub type Map = Vec<f32>;

/// The kinds of frame a set's symbol is drawn differently on.
fn kind(frame: u8) -> u8 {
    match frame {
        93 | 97 => 0,
        3 => 1,
        15 => 2,
        _ => 3,
    }
}

/// The edges around the symbol's place, with a margin.
pub fn map(img: &Rgb, card: &Quad) -> Map {
    let (px, py) = ((AREA[2] - AREA[0]) / W as f32, (AREA[3] - AREA[1]) / H as f32);
    let m = PAD as f32 + 1.0;
    let (w, h) = (W + 2 * PAD + 2, H + 2 * PAD + 2);
    let g = img.flatten(card, [AREA[0] - m * px, AREA[1] - m * py, AREA[2] + m * px, AREA[3] + m * py], w, h).gray();
    let at = |x: usize, y: usize| g.px[y * w + x];
    let (iw, ih) = (w - 2, h - 2);
    let mut e = vec![0.0; iw * ih];
    for y in 0..ih {
        for x in 0..iw {
            let (dx, dy) = (at(x + 2, y + 1) - at(x, y + 1), at(x + 1, y + 2) - at(x + 1, y));
            e[y * iw + x] = dx.hypot(dy).sqrt();
        }
    }
    let mut s = vec![0.0; iw * ih];
    for y in 0..ih {
        for x in 0..iw {
            let (mut v, mut n) = (0.0, 0.0);
            for j in y.saturating_sub(1)..(y + 2).min(ih) {
                for i in x.saturating_sub(1)..(x + 2).min(iw) {
                    v += e[j * iw + i];
                    n += 1.0;
                }
            }
            s[y * iw + x] = v / n;
        }
    }
    s
}

/// The best agreement of a symbol with the map (-1 to 1) and where: moved a little each way.
pub fn agree(map: &Map, symbol: &[f32]) -> (f32, usize, usize) {
    let iw = W + 2 * PAD;
    let mut best = (-1.0, PAD, PAD);
    for oy in 0..=2 * PAD {
        for ox in 0..=2 * PAD {
            let (mut sum, mut sq, mut dot) = (0.0, 0.0, 0.0);
            for y in 0..H {
                let row = &map[(y + oy) * iw + ox..(y + oy) * iw + ox + W];
                for (v, s) in row.iter().zip(&symbol[y * W..(y + 1) * W]) {
                    sum += v;
                    sq += v * v;
                    dot += v * s;
                }
            }
            let n = (W * H) as f32;
            let r = dot / (sq - sum * sum / n).max(1e-3).sqrt();
            if r > best.0 {
                best = (r, ox, oy);
            }
        }
    }
    best
}

/// A piece of a map made comparable: mean 0, length 1.
pub fn piece(map: &Map, ox: usize, oy: usize) -> Vec<f32> {
    let iw = W + 2 * PAD;
    let mut v: Vec<f32> = (0..H).flat_map(|y| map[(y + oy) * iw + ox..(y + oy) * iw + ox + W].to_vec()).collect();
    level(&mut v);
    v
}

fn level(v: &mut [f32]) {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x -= mean);
    let len = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    v.iter_mut().for_each(|x| *x /= len);
}

#[derive(Default)]
pub struct Symbols {
    sets: HashMap<(String, u8), Vec<f32>>,
}

/// What the symbol says about a printing.
#[derive(Clone, Copy, PartialEq)]
pub enum Says {
    /// How alike, -1 to 1.
    Alike(f32),
    /// This set has no symbol.
    Blank,
    /// Not known for this set.
    Nothing,
}

impl Symbols {
    /// The maps of one set's cards on one kind of frame, averaged. None when they do not look alike.
    pub fn learn(&mut self, set: &str, frame: u8, maps: &[Map]) -> Option<f32> {
        let mut mean = piece(maps.first()?, PAD, PAD);
        for _ in 0..3 {
            let mut sum = vec![0.0; W * H];
            for m in maps {
                let (_, ox, oy) = agree(m, &mean);
                sum.iter_mut().zip(piece(m, ox, oy)).for_each(|(s, p)| *s += p);
            }
            level(&mut sum);
            mean = sum;
        }
        let like = maps.iter().map(|m| agree(m, &mean).0).sum::<f32>() / maps.len() as f32;
        if like > 0.6 {
            self.sets.insert((set.to_ascii_uppercase(), kind(frame)), mean);
        }
        Some(like)
    }

    pub fn says(&self, map: &Map, ix: &Index, i: u32) -> Says {
        let set = printed_set(ix, i);
        if NONE.contains(&set.as_str()) {
            return Says::Blank;
        }
        match self.sets.get(&(set, kind(ix.sides[i as usize].frame))) {
            Some(s) => Says::Alike(agree(map, s).0),
            None => Says::Nothing,
        }
    }

    pub fn len(&self) -> usize {
        self.sets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sets.is_empty()
    }

    pub fn write(&self) -> Vec<u8> {
        let mut all: Vec<_> = self.sets.iter().collect();
        all.sort_by(|a, b| a.0.cmp(b.0));
        let mut out = Vec::new();
        for ((set, kind), s) in all {
            out.push(set.len() as u8);
            out.extend(set.as_bytes());
            out.push(*kind);
            let most = s.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
            out.extend(s.iter().map(|v| (v / most * 127.0).round() as i8 as u8));
        }
        let mut z = flate2::write::ZlibEncoder::new(MAGIC.to_vec(), flate2::Compression::best());
        std::io::Write::write_all(&mut z, &out).unwrap();
        z.finish().unwrap()
    }

    pub fn read(bytes: &[u8]) -> Result<Symbols, String> {
        let mut b = Vec::new();
        let packed = bytes.strip_prefix(MAGIC).ok_or("not the set symbols")?;
        std::io::Read::read_to_end(&mut flate2::read::ZlibDecoder::new(packed), &mut b).map_err(|e| e.to_string())?;
        let mut sets = HashMap::new();
        let mut at = 0;
        while at < b.len() {
            let n = b[at] as usize;
            let set = String::from_utf8_lossy(b.get(at + 1..at + 1 + n).ok_or("set symbols cut short")?).into_owned();
            let kind = b[at + 1 + n];
            at += n + 2;
            let mut s: Vec<f32> = b.get(at..at + W * H).ok_or("set symbols cut short")?.iter().map(|v| *v as i8 as f32).collect();
            level(&mut s);
            sets.insert((set, kind), s);
            at += W * H;
        }
        Ok(Symbols { sets })
    }
}
