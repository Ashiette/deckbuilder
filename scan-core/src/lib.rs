//! Recognises a Magic card in a picture, without network. Three steps, the last two checking each other:
//! 1. `outline` + `sides`: the likely outlines of the card in the picture, then its sides exactly;
//! 2. `look` + `index`: the outline whose picture looks like a known card gives the card;
//! 3. `reader`: the collector line at the bottom gives the exact printing (set, number, language, foil).
//!
//! What is printed changed over the years, so step 3 depends on the frame:
//! - 2015 on: "R 0192 / SOC • EN" bottom left (before 2023 "168/269 U / M15 • EN"); ★ for • means foil;
//! - 1998 to 2014: "... Wizards of the Coast, Inc. 182/350", no set code;
//! - before Exodus (1998): no number at all; only the art, the frame, the border and the year help.

pub mod image;
pub mod index;
pub mod look;
pub mod outline;
pub mod reader;
pub mod sides;
pub mod signs;
pub mod symbols;
pub mod text;

use image::{Quad, Rgb};
use index::Index;
use look::{Matcher, fingerprint};
use reader::{Line, Reader};
use serde::Serialize;

/// Under this, the picture alone is enough; between the two, the title has to agree.
const SURE: u16 = 115;
const MAYBE: u16 = 200;
/// As alike as a good photo gets: no better outline is looked for.
const CLEAR: u16 = 50;
/// Another card this close to the best one is a look-alike: the title is read.
const RIVAL: u16 = 45;
/// Printings of the same card this close to the best one could be it: the text decides.
const TIE: u16 = 90;

/// What tells printings apart, in the order of `Scanner::clues`, and how much each counts.
pub const CLUES: usize = 15;
pub const WEIGHTS: [f32; CLUES] = [4.092, 0.533, -0.824, 0.557, 0.212, 0.345, -0.712, 1.396, 0.626, 0.149, 1.422, -0.048, 0.009, 0.318, -0.700];
/// The first printing's share of the likelihood to call it certain.
const EXACT: f32 = 0.9;
/// A card with a single printing: how alike its picture must be to call it certain.
const ALONE: u16 = 85;
/// No card, however bad the photo, is this different from itself: nothing is read.
const NOTHING: u16 = 205;
/// The same as `EXACT` to stop reading.
const DECIDED: f32 = 0.98;

/// How much work one picture is worth: the camera sends several a second.
#[derive(Clone, Copy, Default)]
pub struct Effort<'a> {
    /// Also look for a tilted card, through glare, by its title; if not, only one well placed in the frame.
    pub deep: bool,
    /// Leave the small print for the next picture: this one only says which card it is.
    pub glance: bool,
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

/// The lines read at the bottom of the card, as each kind of frame has them.
#[derive(Default)]
struct Print {
    corner: Vec<Line>,
    copyright: Vec<Line>,
}

struct Seen {
    card: Quad,
    best: Vec<(u32, u16)>,
    matcher: Matcher,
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

    /// More than the two threads a phone is given to read: for measuring many pictures at once.
    pub fn threads(mut self, n: usize) -> Scanner {
        self.reader.threads(n);
        self
    }

    /// The card in a JPEG picture. `guide`: where it is expected (x0, y0, x1, y1 from 0 to 1).
    pub fn recognise_jpeg(&self, jpeg: &[u8], guide: [f32; 4]) -> Result<Option<Found>, String> {
        self.recognise_frame(jpeg, guide, Effort { deep: true, ..Default::default() })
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
        self.recognise_for(img, guide, Effort { deep: true, ..Default::default() })
    }

    /// `effort`: the camera sends several pictures a second and most need little work.
    pub fn recognise_for(&self, img: &Rgb, guide: [f32; 4], effort: Effort) -> Option<Found> {
        if img.w < 60 || img.h < 80 {
            return None;
        }
        let colour = img.shrink(outline::WORK);
        let small = colour.gray();
        let even = small.even();
        let scale = (img.w as f32 / small.w as f32, img.h as f32 / small.h as f32);
        let full = |c: &Quad| c.map(|p| [p[0] * scale.0, p[1] * scale.1]);
        let mut seen: Vec<Seen> = Vec::new();
        for step in 0..if effort.deep { 3 } else { 1 } {
            self.look_at(&colour, &small, &even, guide, step, &mut seen);
            let first = seen.first()?;
            let (side, d) = *first.best.first()?;
            if d <= SURE {
                let mut read = Vec::new();
                if effort.known == Some(&self.index.names[self.index.sides[side as usize].name as usize]) {
                    return Some(self.still_there(side, d));
                }
                let name = self.same_look(img, first, &full, &mut read).unwrap_or(self.index.sides[side as usize].name);
                return self.finish(img, &colour, &small, first.card, name, read, &full, effort.glance);
            }
        }
        if !effort.deep {
            return None;
        }
        let mut tries: Vec<Seen> = Vec::new();
        for s in seen {
            if s.best[0].1 <= NOTHING && tries.iter().all(|o| apart(&o.card, &s.card) > 24.0) {
                tries.push(s);
                if tries.len() == 3 {
                    break;
                }
            }
        }
        // The picture is not enough (glare, blur, a new card): what is written has to agree with it.
        let mut read = Vec::new();
        for s in &tries {
            for Line { text: line, .. } in self.reader.read_lines(img, &full(&s.card), text::TITLE, 0.036, 1) {
                read.push(line.clone());
                let near = |name: u32| self.index.printings(name).iter().map(|&i| self.difference(s, i)).min().unwrap_or(u16::MAX);
                let name = match self.titles.find(&line) {
                    Some((name, alike)) if near(name) <= if alike > 0.9 { MAYBE + 120 } else { MAYBE } => Some(name),
                    _ => None,
                };
                if let Some(name) = name {
                    return self.finish(img, &colour, &small, s.card, name, read, &full, effort.glance);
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
                return self.finish(img, &colour, &small, s.card, self.index.sides[i as usize].name, read, &full, effort.glance);
            }
        }
        None
    }

    /// Looks for the card, best guess first in `seen`. Step 0: where the frame says; 1: anywhere and tilted;
    /// 2: upside down. Each outline has its sides placed exactly before it is compared: many then turn out
    /// to be the same one.
    fn look_at(&self, colour: &Rgb, small: &image::Gray, even: &image::Gray, guide: [f32; 4], step: usize, seen: &mut Vec<Seen>) {
        let outlines = match step {
            0 => outline::outlines(even, guide, 8),
            1 => outline::tilted(even, 18),
            _ => seen.iter().take(8).map(|s| [s.card[2], s.card[3], s.card[0], s.card[1]]).collect(),
        };
        for c in outlines {
            let once = self.sides.better(small, &c);
            if seen.iter().any(|o| apart(&o.card, &once) < 6.0) {
                continue;
            }
            let card = self.sides.better(small, &once);
            if seen.iter().any(|o| apart(&o.card, &card) < 6.0) {
                continue;
            }
            let matcher = Matcher::new(&fingerprint(colour, &card));
            let s = Seen { card, best: self.index.closest(&matcher, 12), matcher };
            let clear = s.best[0].1 <= CLEAR;
            seen.push(s);
            if clear {
                break;
            }
        }
        seen.sort_by_key(|s| s.best[0].1);
    }

    /// How far ahead of the closest other card: a real card is alone, anything else looks a little like many.
    fn ahead(&self, s: &Seen) -> u16 {
        let name = |i: u32| self.index.sides[i as usize].name;
        let (first, d) = s.best[0];
        s.best.iter().find(|b| name(b.0) != name(first)).or(s.best.last()).map_or(0, |b| b.1 - d)
    }

    /// For measuring: the closest card after each step, how different, how far ahead of the next.
    pub fn closest_card(&self, img: &Rgb, guide: [f32; 4]) -> Vec<(u32, u16, u16)> {
        let colour = img.shrink(outline::WORK);
        let small = colour.gray();
        let even = small.even();
        let mut seen = Vec::new();
        (0..3)
            .filter_map(|step| {
                self.look_at(&colour, &small, &even, guide, step, &mut seen);
                seen.first().map(|s| (self.index.sides[s.best[0].0 as usize].name, s.best[0].1, self.ahead(s)))
            })
            .collect()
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
        let line = self.reader.read_lines(img, &full(&seen.card), text::TITLE, 0.036, 1).pop()?.text;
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
    #[allow(clippy::too_many_arguments)]
    fn finish(&self, img: &Rgb, colour: &Rgb, small: &image::Gray, card: Quad, name: u32, read: Vec<String>, full: &dyn Fn(&Quad) -> Quad, glance: bool) -> Option<Found> {
        let seen = |card: Quad| Seen { card, best: Vec::new(), matcher: Matcher::new(&fingerprint(colour, &card)) };
        let least = |s: &Seen| self.index.printings(name).iter().map(|&i| self.difference(s, i)).min().unwrap_or(u16::MAX);
        let mut own = seen(card);
        let new = seen(self.sides.better(small, &self.sides.better(small, &card)));
        // The networks can get lost (an edge that cannot be seen): the card then looks less like itself.
        if least(&new) <= least(&own) + 15 {
            own = new;
        }
        self.which_printing(img, &own, &full(&own.card), name, read, glance)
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
        s.matcher.difference(&self.index.sides[side as usize].print)
    }

    /// Which printing of the card: those that look like it, ranked by everything that tells them apart.
    fn which_printing(&self, img: &Rgb, seen: &Seen, card: &Quad, name: u32, mut read: Vec<String>, glance: bool) -> Option<Found> {
        let side = |i: u32| &self.index.sides[i as usize];
        let mut close: Vec<(u32, u16)> = self.index.printings(name).iter().map(|&i| (i, self.difference(seen, i))).collect();
        close.sort_by_key(|c| c.1);
        let best = close.first()?.1;
        let white = Self::white_border(img, card);
        let mark = if close.iter().any(|c| c.1 <= best + TIE && side(c.0).flags & index::LIST != 0) { self.mark.look(img, card) } else { [0.0, 1.0, 0.0] };
        let symbol = symbols::map(img, card);
        // Reading is nine tenths of the work: the small print is read line by line, only while there is a doubt.
        let near = |modern: bool| close.iter().any(|c| c.1 <= best + TIE && (side(c.0).frame == 15) == modern);
        let (modern, old) = (near(true), near(false));
        let mut print = Print::default();
        let mut line = text::BottomLine::default();
        let (mut ranked, mut clues, mut share) = self.rank(&close, best, None, &print, white, mark, &symbol);
        if modern && !glance {
            // The lower line first: the set, and the language, which nothing else says.
            let lines = self.reader.lines(img, card, text::CORNER, 0.018, 2);
            for (k, l) in lines.into_iter().rev().enumerate() {
                if k > 0 && share > DECIDED {
                    break;
                }
                let Some(l) = self.reader.read_line(img, card, text::CORNER, l) else { continue };
                line.add(&[l.text.clone()], true);
                print.corner.push(l);
                (ranked, clues, share) = self.rank(&close, best, line.exact(&self.index, name), &print, white, mark, &symbol);
            }
        }
        if old && share <= DECIDED && !glance {
            // From the bottom up: the last line usually has the year and the number.
            for l in self.reader.lines(img, card, text::COPYRIGHT, 0.018, 2).into_iter().rev() {
                let Some(l) = self.reader.read_line(img, card, text::COPYRIGHT, l) else { continue };
                let done = l.fits("Wiz") > -1.5;
                line.add(&[l.text.clone()], false);
                print.copyright.push(l);
                if done {
                    break;
                }
            }
            (ranked, clues, share) = self.rank(&close, best, line.exact(&self.index, name), &print, white, mark, &symbol);
        }
        read.extend(print.corner.iter().chain(&print.copyright).map(|l| l.text.clone()));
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
            exact: share > EXACT && (ranked.len() > 1 || best <= ALONE),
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

    /// The printings, likeliest first, their clues, and the first one's share of the likelihood.
    /// `named`: the printing whose set and number were read, whatever the picture looks like.
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn rank(&self, close: &[(u32, u16)], best: u16, named: Option<u32>, print: &Print, white: Option<bool>, mark: [f32; 3], symbol: &symbols::Map) -> (Vec<(f32, u32)>, Vec<(u32, [f32; CLUES])>, f32) {
        let side = |i: u32| &self.index.sides[i as usize];
        let clues: Vec<(u32, [f32; CLUES])> =
            close.iter().filter(|c| c.1 <= best + TIE || Some(c.0) == named).map(|&(i, d)| (i, self.clues(i, d - best.min(d), print, white, mark, symbol))).collect();
        let score = |c: &[f32; CLUES]| c.iter().zip(&WEIGHTS).map(|(a, b)| a * b).sum::<f32>();
        let mut ranked: Vec<(f32, u32)> = clues.iter().map(|(i, c)| (score(c), *i)).collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Stamped promos carry the same number and set as the ordinary card: they do not cast doubt on it.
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
        (ranked, clues, own / all)
    }

    /// Everything that tells one printing from another, as numbers. How much each counts was learnt
    /// (scan-core/train/rank.py).
    #[allow(clippy::too_many_arguments)]
    fn clues(&self, i: u32, further: u16, print: &Print, white: Option<bool>, mark: [f32; 3], symbol: &symbols::Map) -> [f32; CLUES] {
        let s = &self.index.sides[i as usize];
        let modern = s.frame == 15;
        let mut own = text::printed_number(&s.number);
        let set = text::printed_set(&self.index, i);
        // The Salvat magazine's cards: "L41" is number 41 of its part L.
        if set == "PSAL" {
            own = own.trim_start_matches(|c: char| c.is_ascii_uppercase());
        }
        let (corner, copyright) = (&print.corner[..], &print.copyright[..]);
        let best = |lines: &[Line], words: &[String]| -> f32 { if lines.is_empty() { 0.0 } else { lines.iter().flat_map(|l| words.iter().map(|w| l.fits(w))).fold(-8.0, f32::max) } };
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
