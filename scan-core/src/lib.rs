//! Recognises a Magic card in a picture, without network. Three steps, the last two checking each other:
//! 1. `outline`: the likely outlines of the card in the picture;
//! 2. `fingerprint` + `index`: the outline whose picture looks like a known card gives the card;
//! 3. `reader`: the collector line at the bottom gives the exact printing (set, number, language, foil).
//!
//! What is printed changed over the years, so step 3 depends on the frame:
//! - 2015 on: "R 0192 / SOC • EN" bottom left (before 2023 "168/269 U / M15 • EN"); ★ for • means foil;
//! - 1998 to 2014: "... Wizards of the Coast, Inc. 182/350", no set code;
//! - before Exodus (1998): no number at all; only the art, the frame, the border and the year help.

pub mod fingerprint;

pub mod image;
pub mod index;
pub mod outline;
pub mod reader;
pub mod sides;
pub mod signs;
pub mod symbols;
pub mod text;

use fingerprint::{Matcher, fingerprint};
use image::{Quad, Rgb};
use index::Index;
use reader::{Line, Reader};
use serde::Serialize;

/// Under this, the picture alone is enough; between the two, the title has to agree.
const SURE: u16 = 125;
/// The same after moving the corners to make it look as alike as possible.
const ADJUSTED: u16 = 100;
const MAYBE: u16 = 300;
/// As alike as a good photo gets: no better outline is looked for.
const CLEAR: u16 = 45;
/// How many outlines have their sides placed exactly, at each step.
const FINE: usize = 5;
/// Another card this close to the best one is a look-alike: the title is read.
const RIVAL: u16 = 45;
/// Printings of the same card this close to the best one could be it: the text decides.
const TIE: u16 = 90;

/// What tells printings apart, in the order of `Scanner::clues`, and how much each counts.
pub const CLUES: usize = 15;
pub const WEIGHTS: [f32; CLUES] = [3.546, 0.388, -0.608, 0.593, -0.075, 0.356, -1.313, 1.429, 0.647, -0.061, 1.774, -0.070, 0.041, 0.326, -0.700];
/// The first printing's share of the likelihood to call it certain.
const EXACT: f32 = 0.9;

/// How much work one picture is worth: the camera sends several a second.
#[derive(Clone, Copy, Default)]
pub struct Effort<'a> {
    /// Also look for a tilted card, through glare, by its title; if not, only one well placed in the frame.
    pub deep: bool,
    /// The card already counted: if it is still there, its printing is not looked for again.
    pub known: Option<&'a str>,
}

pub struct Scanner {
    symbols: symbols::Symbols,
    sides: sides::Sides,
    star: signs::Sign,
    mark: signs::Sign,
    pub index: Index,
    reader: Reader,
    titles: text::Titles,
}

/// One printing the card can be.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Printing {
    pub scryfall_id: String,
    pub name: String,
    pub set: String,
    pub set_name: String,
    pub number: String,
    pub year: u16,
    pub back: bool,
    pub token: bool,
    pub has_normal: bool,
    pub has_foil: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Found {
    /// Likeliest first.
    pub printings: Vec<Printing>,
    /// The first one is the exact printing: its number or set was read, or no other looks like this.
    pub exact: bool,
    /// Read on the card: "fr"; None when it could not be.
    pub lang: Option<String>,
    /// None: it cannot be told (an older card, or the small print is not readable).
    pub foil: Option<bool>,
    /// The card's corners in the picture, from 0 to 1.
    pub corners: Quad,
    /// How different the picture is from the index: 0 the same, 500 unrelated.
    pub difference: u16,
    /// What was read, for finding out why a card is not recognised.
    pub read: Vec<String>,
    /// Each printing looked at with its clues, for training.
    #[serde(skip)]
    pub clues: Vec<(u32, [f32; CLUES])>,
    /// The foil sign alone: star, dot, neither.
    #[serde(skip)]
    pub star: [f32; 3],
}

struct Seen {
    card: Quad,
    best: Vec<(u32, u16)>,
    matcher: Matcher,
    /// Its sides were placed exactly.
    fine: bool,
}

/// How far apart two outlines are: the sum over the corners.
fn apart(a: &Quad, b: &Quad) -> f32 {
    (0..4).map(|i| (a[i][0] - b[i][0]).hypot(a[i][1] - b[i][1])).sum()
}

impl Scanner {
    pub fn new(index: Index, model: &'static [u8]) -> Result<Scanner, String> {
        let titles = text::Titles::new(&index);
        Ok(Scanner { index, reader: Reader::new(model)?, titles, symbols: symbols::Symbols::read(include_bytes!("../data/symbols.bin"))?, sides: sides::Sides::read(include_bytes!("../data/sides.bin"))?, star: signs::Sign::read(include_bytes!("../data/star.bin"), signs::STAR)?,
            mark: signs::Sign::read(include_bytes!("../data/mark.bin"), signs::MARK)? })
    }

    /// The card in a JPEG picture. `guide`: where it is expected (x0, y0, x1, y1 from 0 to 1).
    pub fn recognise_jpeg(&self, jpeg: &[u8], guide: [f32; 4]) -> Result<Option<Found>, String> {
        self.recognise_frame(jpeg, guide, Effort { deep: true, known: None })
    }

    pub fn recognise_frame(&self, jpeg: &[u8], guide: [f32; 4], effort: Effort) -> Result<Option<Found>, String> {
        Ok(self.recognise_for(&Rgb::from_jpeg(jpeg)?, guide, effort))
    }

    /// The card in a photo taken elsewhere: how much of it the card fills is not known, so several
    /// sizes are tried, from the whole picture down.
    pub fn recognise_photo(&self, jpeg: &[u8]) -> Result<Option<Found>, String> {
        let img = Rgb::from_jpeg(jpeg)?;
        let (w, h) = (img.w as f32, img.h as f32);
        let mut best: Option<Found> = None;
        for part in [0.96, 0.84, 0.72, 0.6, 0.48] {
            let tall = part * h.min(w * 88.0 / 63.0);
            let (x, y) = (tall * 63.0 / 88.0 / w / 2.0, tall / h / 2.0);
            let Some(f) = self.recognise(&img, [0.5 - x, 0.5 - y, 0.5 + x, 0.5 + y]) else { continue };
            let good = f.difference < 120;
            if best.as_ref().is_none_or(|b| (!f.exact, f.difference) < (!b.exact, b.difference)) {
                best = Some(f);
            }
            if good {
                break;
            }
        }
        Ok(best)
    }

    pub fn recognise(&self, img: &Rgb, guide: [f32; 4]) -> Option<Found> {
        self.recognise_for(img, guide, Effort { deep: true, known: None })
    }

    /// `effort`: the camera sends several pictures a second and most need little work.
    pub fn recognise_for(&self, img: &Rgb, guide: [f32; 4], effort: Effort) -> Option<Found> {
        if img.w < 60 || img.h < 80 {
            return None;
        }
        let small = img.gray().shrink(outline::WORK);
        let scale = (img.w as f32 / small.w as f32, img.h as f32 / small.h as f32);
        let full = |c: &Quad| c.map(|p| [p[0] * scale.0, p[1] * scale.1]);
        let look = |card: Quad| {
            let matcher = Matcher::new(&fingerprint(&small, &card));
            Seen { card, best: self.index.closest(&matcher, 12), matcher, fine: false }
        };
        let turned = |c: &Quad| [c[2], c[3], c[0], c[1]];
        // First where the frame says, then anywhere and tilted, then upside down.
        let mut seen: Vec<Seen> = Vec::new();
        for step in 0..if effort.deep { 3 } else { 1 } {
            let more: Vec<Quad> = match step {
                0 => outline::outlines(&small, guide, 12),
                1 => outline::tilted(&small, 28),
                _ => seen.iter().take(8).map(|s| turned(&s.card)).collect(),
            };
            for c in more {
                let s = look(c);
                let clear = s.best.first().is_some_and(|b| b.1 <= CLEAR);
                seen.push(s);
                if clear {
                    break;
                }
            }
            seen.sort_by_key(|s| s.best.first().map_or(u16::MAX, |b| b.1));
            // The likeliest outlines with their sides placed exactly: the right one then looks far more alike.
            if seen.first()?.best.first()?.1 > CLEAR {
                let mut fine: Vec<Seen> = Vec::new();
                for s in seen.iter().filter(|s| !s.fine) {
                    let q = self.sides.better(&small, &s.card);
                    if fine.iter().any(|o| apart(&o.card, &q) < 8.0) {
                        continue;
                    }
                    let mut new = look(self.sides.better(&small, &q));
                    new.fine = true;
                    let clear = new.best[0].1 <= CLEAR;
                    fine.push(new);
                    if clear || fine.len() == FINE {
                        break;
                    }
                }
                seen.extend(fine);
                seen.sort_by_key(|s| s.best.first().map_or(u16::MAX, |b| b.1));
            }
            let first = seen.first()?;
            let (side, d) = *first.best.first()?;
            if d <= SURE {
                let mut read = Vec::new();
                if effort.known == Some(&self.index.names[self.index.sides[side as usize].name as usize]) {
                    return Some(self.still_there(side, d));
                }
                let name = self.same_look(img, first, &full, &mut read).unwrap_or(self.index.sides[side as usize].name);
                return self.finish(img, &small, first.card, name, read, &full);
            }
        }
        if !effort.deep {
            return None;
        }
        // Nearly right corners make a card look like others: move them towards the likeliest cards.
        let mut tries: Vec<Seen> = Vec::new();
        for s in &seen {
            if tries.iter().all(|o| apart(&o.card, &s.card) > 24.0) {
                let (q, d) = s.best.iter().take(2).map(|b| self.adjust(&small, s.card, b.0, &[0.02, 0.008])).min_by_key(|a| a.1)?;
                let new = look(q);
                if d <= ADJUSTED && new.best[0].1 <= d {
                    let name = self.index.sides[new.best[0].0 as usize].name;
                    return self.finish(img, &small, q, name, Vec::new(), &full);
                }
                tries.push(new);
                if tries.len() == 4 {
                    break;
                }
            }
        }
        // The picture is not enough (glare, blur, a new card): what is written has to agree with it.
        tries.sort_by_key(|s| s.best[0].1);
        let mut read = Vec::new();
        for s in tries.iter().take(3) {
            for Line { text: line, .. } in self.reader.read_lines(img, &full(&s.card), text::TITLE, 0.036, 1) {
                read.push(line.clone());
                let near = |name: u32| self.index.printings(name).iter().map(|&i| self.difference(s, i)).min().unwrap_or(u16::MAX);
                let name = match self.titles.find(&line) {
                    Some((name, alike)) if near(name) <= if alike > 0.9 { MAYBE + 40 } else { MAYBE } => Some(name),
                    _ => None,
                };
                if let Some(name) = name {
                    return self.finish(img, &small, s.card, name, read, &full);
                }
            }
        }
        // A title in another language: the set and the number, which must also look alike.
        for s in tries.iter().take(2) {
            let mut line = text::BottomLine::default();
            let texts: Vec<String> = self.reader.read_lines(img, &full(&s.card), text::CORNER, 0.018, 2).into_iter().map(|t| t.text).collect();
            line.add(&texts, true);
            read.extend(texts);
            if let Some(i) = line.any(&self.index).filter(|&i| self.difference(s, i) <= MAYBE) {
                return self.finish(img, &small, s.card, self.index.sides[i as usize].name, read, &full);
            }
        }
        None
    }

    /// The card that was already counted: nothing more to find out.
    fn still_there(&self, side: u32, difference: u16) -> Found {
        Found {
            printings: vec![self.printing(side)],
            exact: false,
            lang: None,
            foil: None,
            corners: [[0.0; 2]; 4],
            difference,
            read: Vec::new(),
            clues: Vec::new(),
            star: [0.0, 0.0, 1.0],
        }
    }

    /// Different cards can share a picture (tokens, test cards, cards under another name): the title decides.
    fn same_look(&self, img: &Rgb, seen: &Seen, full: &dyn Fn(&Quad) -> Quad, read: &mut Vec<String>) -> Option<u32> {
        let side = |i: u32| &self.index.sides[i as usize];
        let best = seen.best[0].1;
        let rivals: Vec<u32> = seen.best.iter().filter(|b| b.1 <= best + RIVAL).map(|b| b.0).collect();
        if rivals.iter().all(|&i| side(i).name == side(rivals[0]).name) {
            return None;
        }
        let (corners, _) = self.adjust(&img.gray().shrink(outline::WORK), seen.card, rivals[0], &[0.012, 0.006, 0.003]);
        let line = self.reader.read_lines(img, &full(&corners), text::TITLE, 0.036, 1).pop()?.text;
        read.push(line.clone());
        let like = |i: u32| text::same_title(&line, &self.index.names[side(i).title as usize]);
        let (i, much) = rivals.iter().map(|&i| (i, like(i))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        match self.titles.find(&line) {
            // The title of a card that is not among the look-alikes at all.
            Some((name, alike)) if alike > 0.85 && alike > much && self.index.printings(name).iter().any(|&i| self.difference(seen, i) <= MAYBE) => Some(name),
            _ => (much > 0.5).then(|| side(i).name),
        }
    }

    /// The card is known: its corners exactly, then which printing it is.
    fn finish(&self, img: &Rgb, small: &image::Gray, card: Quad, name: u32, read: Vec<String>, full: &dyn Fn(&Quad) -> Quad) -> Option<Found> {
        let m = Matcher::new(&fingerprint(small, &card));
        let side = *self.index.printings(name).iter().min_by_key(|&&i| index::mix(m.differences(&self.index.sides[i as usize].print)))?;
        let corners = self.settle(small, card, side);
        let seen = Seen { card: corners, best: Vec::new(), matcher: Matcher::new(&fingerprint(small, &corners)), fine: true };
        self.which_printing(img, &seen, &full(&corners), name, read)
    }

    /// The corners exactly, by the sides' networks; by trial when these get lost.
    fn settle(&self, small: &image::Gray, card: Quad, side: u32) -> Quad {
        let stored = &self.index.sides[side as usize].print;
        let score = |q: &Quad| index::mix(Matcher::new(&fingerprint(small, q)).differences(stored));
        let better = |q: &Quad| self.sides.better(small, &self.sides.better(small, q));
        let q = better(&card);
        let d = score(&q);
        if d <= score(&card) + 15 && d <= SURE {
            return q;
        }
        let (a, da) = self.adjust(small, card, side, &[0.012, 0.006, 0.003]);
        let b = better(&a);
        let db = score(&b);
        [(b, db), (q, d), (a, da + 25)].into_iter().min_by_key(|c| c.1).unwrap().0
    }

    /// Moves the corners little by little while the picture gets closer to the card it is known to be:
    /// the bottom line can only be read where it is expected.
    fn adjust(&self, small: &image::Gray, card: Quad, side: u32, steps: &[f32]) -> (Quad, u16) {
        let stored = &self.index.sides[side as usize].print;
        let score = |q: &Quad| index::mix(Matcher::new(&fingerprint(small, q)).differences(stored));
        let mut q = card;
        let mut best = score(&q);
        let height = q[3][1] - q[0][1];
        for step in steps {
            let step = step * height.abs();
            for _ in 0..2 {
                let before = best;
                // Each edge, then each corner.
                for group in [&[0usize, 1][..], &[1, 2], &[2, 3], &[3, 0], &[0], &[1], &[2], &[3]] {
                    for d in [[step, 0.0], [-step, 0.0], [0.0, step], [0.0, -step]] {
                        let mut t = q;
                        group.iter().for_each(|&i| t[i] = [t[i][0] + d[0], t[i][1] + d[1]]);
                        let s = score(&t);
                        if s < best {
                            (q, best) = (t, s);
                        }
                    }
                }
                if best == before {
                    break;
                }
            }
        }
        (q, best)
    }

    /// Is the border white? None when it cannot be told (a coloured or missing border).
    fn white_border(img: &Rgb, card: &Quad) -> Option<bool> {
        let edge = |part| img.flatten(card, part, 24, 24).gray().px;
        let mut ring: Vec<f32> = [[0.012, 0.2, 0.028, 0.8], [0.972, 0.2, 0.988, 0.8], [0.2, 0.008, 0.8, 0.02]].into_iter().flat_map(edge).collect();
        let mut all = edge([0.05, 0.05, 0.95, 0.95]);
        ring.sort_by(f32::total_cmp);
        all.sort_by(f32::total_cmp);
        let at = |v: &[f32], p: f32| v[((v.len() - 1) as f32 * p) as usize];
        let (dark, light) = (at(&all, 0.03), at(&all, 0.97));
        let r = (at(&ring, 0.5) - dark) / (light - dark).max(20.0);
        if r > 0.72 { Some(true) } else if r < 0.35 { Some(false) } else { None }
    }

    fn difference(&self, s: &Seen, side: u32) -> u16 {
        index::mix(s.matcher.differences(&self.index.sides[side as usize].print))
    }

    /// Which printing of the card: those that look like it, ranked by everything that tells them apart.
    fn which_printing(&self, img: &Rgb, seen: &Seen, card: &Quad, name: u32, mut read: Vec<String>) -> Option<Found> {
        let side = |i: u32| &self.index.sides[i as usize];
        let mut close: Vec<(u32, u16)> = self.index.printings(name).iter().map(|&i| (i, self.difference(seen, i))).collect();
        close.sort_by_key(|c| c.1);
        let best = close.first()?.1;
        // The small print of each kind of frame still possible. One old printing alone: nothing to read
        // (a recent one still says its language).
        let near = |modern: bool| close.iter().any(|c| c.1 <= best + TIE && (side(c.0).frame == 15) == modern);
        let one = close.iter().filter(|c| c.1 <= best + TIE).count() == 1;
        let corner = if near(true) { self.reader.read_lines(img, card, text::CORNER, 0.018, 2) } else { Vec::new() };
        let mut copyright = Vec::new();
        if near(false) && !one {
            // From the bottom up: the last line usually has the year and the number.
            for l in self.reader.lines(img, card, text::COPYRIGHT, 0.018, 2).into_iter().rev() {
                let Some(l) = self.reader.read_line(img, card, text::COPYRIGHT, l) else { continue };
                let done = l.fits("Wiz") > -1.5;
                copyright.push(l);
                if done {
                    break;
                }
            }
        }
        read.extend(corner.iter().chain(&copyright).map(|l| l.text.clone()));
        let mut line = text::BottomLine::default();
        let texts = |l: &[Line]| -> Vec<String> { l.iter().map(|l| l.text.clone()).collect() };
        line.add(&texts(&corner), true);
        line.add(&texts(&copyright), false);
        // A set and a number that name this card settle it, whatever the picture looks like.
        let named = line.exact(&self.index, name);
        close.retain(|c| c.1 <= best + TIE || Some(c.0) == named);
        let white = Self::white_border(img, card);
        let mark = if close.iter().any(|c| side(c.0).flags & index::LIST != 0) { self.mark.look(img, card) } else { [0.0, 1.0, 0.0] };
        let symbol = symbols::map(img, card);
        let clues: Vec<(u32, [f32; CLUES])> = close
            .iter()
            .map(|&(i, d)| (i, self.clues(i, d - best.min(d), &corner, &copyright, white, mark, &symbol)))
            .collect();
        let score = |c: &[f32; CLUES]| c.iter().zip(&WEIGHTS).map(|(a, b)| a * b).sum::<f32>();
        let mut ranked: Vec<(f32, u32)> = clues.iter().map(|(i, c)| (score(c), *i)).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        // The first one's share of the likelihood. Stamped promos carry the same number and set as the
        // ordinary card: they do not cast doubt on it.
        let label = |i: u32| (text::printed_set(&self.index, i), text::printed_number(&side(i).number).to_string(), side(i).flags & index::LIST);
        let first = label(ranked[0].1);
        let (mut own, mut all) = (0.0, 0.0);
        for r in &ranked {
            let p = (r.0 - ranked[0].0).exp();
            all += p;
            if label(r.1) == first {
                own += p;
            }
        }
        // The printing itself often says it: many exist in only one of the two.
        let top = side(ranked[0].1);
        let star = if top.frame == 15 && top.year >= 2014 { self.star.look(img, card) } else { [0.0, 0.0, 1.0] };
        let foil = match (top.flags & index::HAS_NORMAL != 0, top.flags & index::HAS_FOIL != 0) {
            (false, true) => Some(true),
            (true, false) => Some(false),
            _ if star[0] > 0.6 => Some(true),
            _ if star[1] > 0.6 => Some(false),
            _ => None,
        };
        Some(Found {
            exact: own / all > EXACT && (ranked.len() > 1 || best <= SURE),
            lang: line.lang.clone(),
            foil,
            corners: card.map(|p| [p[0] / img.w as f32, p[1] / img.h as f32]),
            difference: best,
            read,
            printings: ranked.iter().take(24).map(|r| self.printing(r.1)).collect(),
            clues,
            star,
        })
    }

    /// Everything that tells one printing from another, as numbers. How much each counts was learnt
    /// (scan-core/train/rank.py).
    #[allow(clippy::too_many_arguments)]
    fn clues(&self, i: u32, further: u16, corner: &[Line], copyright: &[Line], white: Option<bool>, mark: [f32; 3], symbol: &symbols::Map) -> [f32; CLUES] {
        let s = &self.index.sides[i as usize];
        let modern = s.frame == 15;
        let own = text::printed_number(&s.number);
        let set = text::printed_set(&self.index, i);
        let best = |lines: &[Line], words: &[String]| -> f32 { lines.iter().flat_map(|l| words.iter().map(|w| l.fits(w))).fold(-8.0, f32::max) };
        // 1998's Exodus is the first set with numbers.
        let numbered = s.year >= 1998 && !set.starts_with("WC") && own.starts_with(|c: char| c.is_ascii_digit());
        let bare = own.trim_start_matches('0');
        let number = if !numbered {
            0.0
        } else if modern {
            best(corner, &[format!("{bare:0>3}/"), format!("{bare}/"), format!("{bare:0>4}"), format!("{bare:0>3}")])
        } else {
            best(copyright, &[format!("{bare}/")])
        };
        let code = if modern { best(corner, &[format!("{set}E"), format!("{set} "), set.clone()]) } else { 0.0 };
        let y = s.year;
        let year = if modern { 0.0 } else { best(copyright, &[format!("{y} Wiz"), format!("{y}Wiz")]).max(best(copyright, &[format!("{} Wiz", y - 1), format!("{}Wiz", y - 1)]) - 1.5) };
        let (alike, blank) = match self.symbols.says(symbol, &self.index, i) {
            symbols::Says::Alike(a) => (a, 0.0),
            symbols::Says::Blank => (0.0, 1.0),
            symbols::Says::Nothing => (0.45, 0.0),
        };
        let is = |yes: bool| if yes { 1.0 } else { 0.0 };
        let listed = s.flags & index::LIST != 0;
        let edge = white.is_some_and(|w| w != (s.flags & index::WHITE_BORDER != 0));
        [
            -(further as f32) / 45.0,
            number,
            is(!numbered),
            code,
            is(modern),
            year,
            is(edge),
            (if listed { mark[0] } else { mark[1] } + 0.5 * mark[2]).max(0.02).ln(),
            is(listed),
            is(s.flags & index::PROMO != 0 && !listed),
            alike,
            blank,
            number.max(-3.0),
            code.max(-3.0),
            is(s.flags & index::RARE != 0),
        ]
    }

    /// For measuring.
    pub fn read_strip(&self, strip: &Rgb) -> Option<String> {
        self.reader.read(strip).ok().map(|l| l.text)
    }

    pub fn printing(&self, i: u32) -> Printing {
        let s = &self.index.sides[i as usize];
        let (set, set_name) = self.index.sets[s.set as usize].clone();
        Printing {
            scryfall_id: index::uuid(&s.id),
            name: self.index.names[s.name as usize].clone(),
            set,
            set_name,
            number: s.number.clone(),
            year: s.year,
            back: s.flags & index::BACK != 0,
            token: s.flags & index::TOKEN != 0,
            has_normal: s.flags & index::HAS_NORMAL != 0,
            has_foil: s.flags & index::HAS_FOIL != 0,
        }
    }
}
