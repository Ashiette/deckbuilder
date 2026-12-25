//! Recognises the Magic cards in a picture, without network, also lying on each other. Three steps, the last two
//! checking each other:
//! 1. `find` + `sides`: every card in the picture, which one lies on which, then their sides exactly;
//! 2. `look` + `index`: what shows of each card is compared with every card there is;
//! 3. `reader`: the collector line at the bottom gives the exact printing (set, number, language, foil).
//!
//! What is printed changed over the years, so step 3 depends on the frame:
//! - 2015 on: "R 0192 / SOC • EN" bottom left (before 2023 "168/269 U / M15 • EN"); ★ for • means foil;
//! - 1998 to 2014: "... Wizards of the Coast, Inc. 182/350", no set code;
//! - before Exodus (1998): no number at all; only the art, the frame, the border and the year help.

pub mod find;
pub mod image;
pub mod index;
pub mod look;
pub mod reader;
pub mod sides;
pub mod signs;
pub mod symbols;
pub mod text;

use find::{Finder, Table, tall};
use image::{Gray, Quad, Rgb};
use index::Index;
use look::{Matcher, covered, fingerprint};
use reader::{Line, Reader};
use serde::Serialize;
use std::cell::Cell;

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
/// How much likelier than English another language has to be.
const FOREIGN: f32 = 2.0;
/// The same as `EXACT` to stop reading.
const DECIDED: f32 = 0.98;

/// Far ahead of every other card says more than being alike: how alike at least, and how far ahead (measured with
/// `scan-tables --far`), for a card seen whole, one of which more than `MOSTLY` shows, or more than `PARTLY`.
const WHOLE_AHEAD: (u16, u16) = (175, 25);
/// The same when the title cannot be read.
const ALONE_AHEAD: u16 = 45;
const MOSTLY_AHEAD: (u16, u16) = (200, 45);
const PARTLY_AHEAD: (u16, u16) = (190, 60);
/// The same among the cards whose title starts with what was read.
const STARTS: u16 = 270;
const STARTS_AHEAD: u16 = 30;
/// Under this much of the card, moving its hidden sides finds anything.
const SEARCH: f32 = 0.25;
const SEARCH_COST: usize = 2;
const MOSTLY: f32 = 0.6;
const PARTLY: f32 = 0.35;
/// The least of a card that has to show for its picture to name it.
const WHOLE: f32 = 0.95;
/// The finder's share of the phone's cores.
const THREADS: usize = 3;
/// What reading costs, in lines as short as the collector number.
const TITLE_COST: usize = 2;
const COPYRIGHT_COST: usize = 3;

/// How much work one picture is worth: the camera sends several a second.
#[derive(Clone, Copy)]
pub struct Effort<'a> {
    /// How much may be read (see the costs above). 0: only which cards, by their pictures.
    pub read: usize,
    /// The cards already counted: nothing more is looked up about them.
    pub known: &'a [String],
}

impl Default for Effort<'_> {
    fn default() -> Self {
        Effort { read: 5, known: &[] }
    }
}

impl Effort<'_> {
    /// A photo: there is time.
    pub const FULL: Effort<'static> = Effort { read: 1000, known: &[] };
}

/// One card seen in a picture.
#[derive(Debug, Clone, Serialize)]
pub struct Card {
    /// Its corners in the picture, from 0 to 1, the card's own top left first; can be outside.
    pub corners: Quad,
    /// How sure it is a card, and how much of it shows.
    pub sure: f32,
    pub shows: f32,
    /// None: a card, but not known which (yet).
    pub found: Option<Found>,
}

/// The picture at a few sizes: each card is looked at where it is about 300 pixels high.
struct Sizes<'a> {
    img: &'a Rgb,
    made: Vec<(std::cell::OnceCell<(Rgb, Gray)>, usize)>,
}

impl Sizes<'_> {
    fn new(img: &Rgb) -> Sizes<'_> {
        let mut made = Vec::new();
        for rows in [360, 720, 1440] {
            made.push((std::cell::OnceCell::new(), rows.min(img.h)));
            if rows >= img.h {
                break;
            }
        }
        Sizes { img, made }
    }

    /// The picture for a card this high, and how much smaller it is.
    fn of(&self, tall: f32) -> (&(Rgb, Gray), f32, f32) {
        let (cell, rows) = self.made.iter().find(|m| tall * m.1 as f32 / self.img.h as f32 >= 230.0).unwrap_or(self.made.last().unwrap());
        let made = cell.get_or_init(|| {
            let c = self.img.shrink(*rows);
            let g = c.gray();
            (c, g)
        });
        (made, made.0.w as f32 / self.img.w as f32, made.0.h as f32 / self.img.h as f32)
    }
}

pub struct Scanner {
    symbols: symbols::Symbols,
    finder: Finder,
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

thread_local! {
    /// For measuring (`closest_cards`).
    static CLOSEST: Cell<Option<(u32, u16, u16)>> = const { Cell::new(None) };
}

struct Seen {
    /// In the picture's pixels.
    card: Quad,
    best: Vec<(u32, u16)>,
    matcher: Matcher,
}

/// What can be seen of a card: only that is used.
struct Shows {
    all: f32,
    whole: bool,
    /// How far along the title can be read, from its start (0 to 1).
    title: f32,
    symbol: bool,
    corner: bool,
    copyright: bool,
    border: bool,
}

/// What may still be read in this picture.
struct Budget(Cell<usize>);

impl Budget {
    fn take(&self, cost: usize) -> bool {
        let left = self.0.get();
        self.0.set(left.saturating_sub(cost));
        left >= cost
    }
}

/// How far apart two outlines are: the sum over the corners.
fn apart(a: &Quad, b: &Quad) -> f32 {
    (0..4).map(|i| (a[i][0] - b[i][0]).hypot(a[i][1] - b[i][1])).sum()
}

impl Scanner {
    pub fn new(index: Index, model: &'static [u8]) -> Result<Scanner, String> {
        let titles = text::Titles::new(&index);
        Ok(Scanner { index, finder: Finder::new(include_bytes!("../data/find.onnx"), include_bytes!("../data/fit.onnx"), THREADS)?, reader: Reader::new(model)?, titles, symbols: symbols::Symbols::read(include_bytes!("../data/symbols.bin"))?, sides: sides::Sides::read(include_bytes!("../data/sides.bin"))?, star: signs::Sign::read(include_bytes!("../data/star.bin"), signs::STAR)?,
            mark: signs::Sign::read(include_bytes!("../data/mark.bin"), signs::MARK)? })
    }

    /// More than the two threads a phone is given to read: for measuring many pictures at once.
    pub fn threads(mut self, n: usize) -> Scanner {
        self.reader.threads(n);
        self
    }

    /// Every card in the picture, the middle ones first.
    pub fn scan(&self, img: &Rgb, effort: Effort) -> Vec<Card> {
        let Ok(table) = self.finder.cards(img) else { return Vec::new() };
        let sizes = Sizes::new(img);
        let budget = Budget(Cell::new(effort.read));
        let (w, h) = (img.w as f32, img.h as f32);
        let middle = |q: &Quad| q.iter().fold([0.0, 0.0], |a, p| [a[0] + p[0] / 4.0, a[1] + p[1] / 4.0]);
        let away = |i: &usize| {
            let m = middle(&table.spots[*i].card);
            (m[0] - w / 2.0).hypot(m[1] - h / 2.0)
        };
        let mut order: Vec<usize> = (0..table.spots.len()).collect();
        order.sort_by(|a, b| away(a).total_cmp(&away(b)));
        order
            .into_iter()
            .map(|i| {
                let (card, found) = self.one(img, &sizes, &table, i, effort.known, &budget);
                Card { corners: card.map(|p| [p[0] / w, p[1] / h]), sure: table.spots[i].sure, shows: table.spots[i].shows, found }
            })
            .collect()
    }

    pub fn scan_jpeg(&self, jpeg: &[u8], effort: Effort) -> Result<Vec<Card>, String> {
        Ok(self.scan(&Rgb::from_jpeg(jpeg)?, effort))
    }

    /// The one card a picture is about, for measuring: the most of it inside `guide` (x0, y0, x1, y1 from 0 to 1).
    pub fn recognise(&self, img: &Rgb, guide: [f32; 4]) -> Option<Found> {
        let mid = [(guide[0] + guide[2]) / 2.0, (guide[1] + guide[3]) / 2.0];
        let size = |c: &Card| tall(&c.corners);
        let all = self.scan(img, Effort::FULL);
        let best = all.into_iter().filter(|c| find::inside(&c.corners, mid)).max_by(|a, b| (a.shows * size(a)).total_cmp(&(b.shows * size(b))))?;
        best.found
    }

    pub fn recognise_jpeg(&self, jpeg: &[u8], guide: [f32; 4]) -> Result<Option<Found>, String> {
        Ok(self.recognise(&Rgb::from_jpeg(jpeg)?, guide))
    }

    /// One card of the table: its corners exactly, and which one it is.
    fn one(&self, img: &Rgb, sizes: &Sizes, table: &Table, i: usize, known: &[String], budget: &Budget) -> (Quad, Option<Found>) {
        let spot = &table.spots[i];
        let (made, kx, ky) = sizes.of(tall(&spot.card));
        let (colour, gray) = (&made.0, &made.1);
        let shows = |part| table.shows(i, part);
        let lerp = |k: usize| text::TITLE[0] + (text::TITLE[2] - text::TITLE[0]) * k as f32 / 12.0;
        let all = shows([0.0, 0.0, 1.0, 1.0]);
        let whole = all >= WHOLE;
        let start = spot.card.map(|p| [p[0] * kx, p[1] * ky]);
        let seen = [[0.0, 0.0, 0.1, 1.0], [0.9, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 0.08], [0.0, 0.92, 1.0, 1.0]].map(|p| whole || shows(p) > 0.7);
        let look = |card: Quad| -> Option<Seen> {
            let print = if whole { fingerprint(colour, &card) } else { covered(colour, &card, |p| table.seen(i, [p[0] / kx, p[1] / ky]))? };
            let matcher = Matcher::new(&print);
            Some(Seen { card, best: self.index.closest(&matcher, 12, if whole { 2500 } else { 12000 }), matcher })
        };
        let near = |s: &Option<Seen>| s.as_ref().map_or(u16::MAX, |s| s.best[0].1);
        let once = self.sides.better_where(gray, &start, seen);
        let exact = self.sides.better_where(gray, &once, seen);
        // An edge that cannot be told from what is around it sends the networks away.
        let lost = apart(&exact, &start) > 0.3 * tall(&start);
        let mut best = look(if lost { start } else { exact });
        if near(&best) > CLEAR && !lost {
            let own = look(start);
            if near(&own) + 15 < near(&best) {
                best = own;
            }
        }
        if near(&best) > SURE {
            // The finder can take a card for one upside down: in a corner of the picture, in the dark.
            let c = best.as_ref().map_or(start, |s| s.card);
            let turned = look([c[2], c[3], c[0], c[1]]);
            if near(&turned) + 30 < near(&best) {
                best = turned;
            }
        }
        // The title's twelfths that show, one after the other from the left.
        let title = if whole { 1.0 } else { (1..=12).take_while(|k| shows([lerp(k - 1), text::TITLE[1], lerp(*k), text::TITLE[3]]) > 0.85).count() as f32 / 12.0 };
        // A side that cannot be seen is only guessed, and three hundredths of the card are enough to miss it: it is
        // moved a little to both sides, and stays where the card looks the most like one that exists.
        if let Some(b) = best.as_mut().filter(|b| all >= SEARCH && all < WHOLE && !self.is_clear(b, all)) {
            if (title < 0.99 || budget.0.get() > 100) && budget.take(SEARCH_COST) {
                for step in [0.035, 0.018] {
                    for side in (0..4).filter(|&k| !seen[k]) {
                        for d in [step, -step] {
                            let mut unit: Quad = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
                            let (a, z, axis) = [(0, 3, 0), (1, 2, 0), (0, 1, 1), (3, 2, 1)][side];
                            unit[a][axis] += d;
                            unit[z][axis] += d;
                            let m = image::Homography::unit_to(&b.card);
                            if let Some(new) = look(unit.map(|p| m.map(p))).filter(|n| n.best[0].1 < b.best[0].1) {
                                *b = new;
                                break;
                            }
                        }
                    }
                }
            }
        }
        let back = |c: &Quad| c.map(|p| [p[0] / kx, p[1] / ky]);
        let Some(mut s) = best else { return (spot.card, None) };
        s.card = back(&s.card);
        let part = Shows {
            all,
            whole,
            title,
            symbol: whole || shows([0.7, 0.55, 0.96, 0.63]) > 0.95,
            corner: whole || shows(text::CORNER) > 0.95,
            copyright: whole || shows(text::COPYRIGHT) > 0.9,
            border: whole,
        };
        let card = s.card;
        (card, self.which_card(img, &s, &part, known, budget))
    }

    /// Is the picture alone enough to name the card?
    fn is_clear(&self, s: &Seen, all: f32) -> bool {
        let d = s.best[0].1;
        let ahead = self.ahead(s);
        let by = |(most, least): (u16, u16)| d <= most && ahead >= least;
        match all {
            _ if all >= WHOLE => d <= SURE || by(WHOLE_AHEAD),
            _ if all >= MOSTLY => by(MOSTLY_AHEAD),
            _ if all >= PARTLY => by(PARTLY_AHEAD),
            _ => false,
        }
    }

    /// Which card, then which printing. None when it is not certain.
    fn which_card(&self, img: &Rgb, s: &Seen, part: &Shows, known: &[String], budget: &Budget) -> Option<Found> {
        let mut read = Vec::new();
        let (side, d) = s.best[0];
        let name = self.index.sides[side as usize].name;
        CLOSEST.with(|c| c.set(Some((name, d, self.ahead(s)))));
        let mut clear = self.is_clear(s, part.all);
        let mut title: Option<Vec<Line>> = None;
        // A card it does not know looks a little like others: the title must not say something else.
        if clear && part.whole && d > SURE {
            if budget.take(TITLE_COST) {
                title = Some(self.reader.read_lines(img, &s.card, text::TITLE, 0.036, 1));
            }
            let own = &self.index.names[self.index.sides[side as usize].title as usize];
            clear = match title.iter().flatten().next().filter(|l| l.text.chars().filter(|c| c.is_alphabetic()).count() >= 5) {
                Some(l) => text::same_title(&l.text, own) > 0.5,
                None => self.ahead(s) >= ALONE_AHEAD,
            };
        }
        if clear {
            if known.contains(&self.index.names[name as usize]) {
                return Some(self.still_there(side, d, &s.card, img));
            }
            let name = if part.title > 0.99 && title.is_none() { self.same_look(img, s, &mut read, budget).unwrap_or(name) } else { name };
            return self.which_printing(img, s, part, name, read, budget);
        }
        // The picture is not enough (glare, blur, little of it shows): what is written has to agree with it.
        if d > NOTHING && part.whole {
            return None;
        }
        if part.title > 0.99 && (title.is_some() || budget.take(TITLE_COST)) {
            for Line { text: line, .. } in title.unwrap_or_else(|| self.reader.read_lines(img, &s.card, text::TITLE, 0.036, 1)) {
                read.push(line.clone());
                if let Some((name, alike)) = self.titles.find(&line) {
                    let near = self.index.printings(name).iter().map(|&i| self.difference(s, i)).min().unwrap_or(u16::MAX);
                    // Of a covered card, only a strip may show: a title read well is then enough.
                    let written = !part.whole && alike >= if line.len() >= 8 { 0.88 } else { 0.99 };
                    if written || near <= if alike > 0.9 { MAYBE + 120 } else { MAYBE } {
                        return self.which_printing(img, s, part, name, read, budget);
                    }
                }
            }
        }
        // Only the start of the title shows (a hand of cards): the cards that start so, if one is far more alike.
        if part.title > 0.3 && part.title <= 0.99 && budget.take(TITLE_COST) {
            let mut area = text::TITLE;
            area[2] = area[0] + (area[2] - area[0]) * part.title;
            if let Some(Line { text: line, .. }) = self.reader.read_lines(img, &s.card, area, 0.036, 1).pop() {
                read.push(line.clone());
                let near = |name: u32| self.index.printings(name).iter().map(|&i| self.difference(s, i)).min().unwrap_or(u16::MAX);
                let mut all: Vec<(u16, u32)> = self.titles.starting(&line).into_iter().map(|n| (near(n), n)).collect();
                all.sort();
                let ahead = all.get(1).map_or(u16::MAX, |b| b.0 - all[0].0);
                if let Some(&(_, name)) = all.first().filter(|a| a.0 <= STARTS && ahead >= STARTS_AHEAD) {
                    return self.which_printing(img, s, part, name, read, budget);
                }
            }
        }
        // A title in another language: the set and the number, which must also look alike.
        if part.corner && budget.take(2) {
            let mut line = text::BottomLine::default();
            let texts: Vec<String> = self.reader.read_lines(img, &s.card, text::CORNER, 0.018, 2).into_iter().map(|t| t.text).collect();
            line.add(&texts, true);
            read.extend(texts);
            if let Some(i) = line.any(&self.index).filter(|&i| self.difference(s, i) <= MAYBE) {
                return self.which_printing(img, s, part, self.index.sides[i as usize].name, read, budget);
            }
        }
        None
    }

    /// How far ahead of the closest other card: a real card is alone, anything else looks a little like many.
    fn ahead(&self, s: &Seen) -> u16 {
        let name = |i: u32| self.index.sides[i as usize].name;
        let (first, d) = s.best[0];
        s.best.iter().find(|b| name(b.0) != name(first)).or(s.best.last()).map_or(0, |b| b.1 - d)
    }

    /// For measuring: each card found with its closest card, how different, how far ahead of the next.
    pub fn closest_cards(&self, img: &Rgb) -> (Table, Vec<(u32, u16, u16)>) {
        let table = self.finder.cards(img).unwrap();
        let sizes = Sizes::new(img);
        let all = (0..table.spots.len()).map(|i| {
            let f = CLOSEST.with(|c| { c.set(None); self.one(img, &sizes, &table, i, &[], &Budget(Cell::new(1000))); c.get() });
            f.unwrap_or((u32::MAX, u16::MAX, 0))
        }).collect();
        (table, all)
    }

    /// The card that was already counted: nothing more to find out.
    fn still_there(&self, side: u32, difference: u16, card: &Quad, img: &Rgb) -> Found {
        Found {
            printings: vec![self.printing(side)],
            exact: false,
            lang: None,
            foil: None,
            corners: card.map(|p| [p[0] / img.w as f32, p[1] / img.h as f32]),
            difference,
            read: Vec::new(),
            clues: Vec::new(),
            star: [0.0, 0.0, 1.0],
        }
    }

    /// Different cards can share a picture (tokens, test cards, cards under another name): the title decides.
    fn same_look(&self, img: &Rgb, seen: &Seen, read: &mut Vec<String>, budget: &Budget) -> Option<u32> {
        let side = |i: u32| &self.index.sides[i as usize];
        let best = seen.best[0].1;
        let rivals: Vec<u32> = seen.best.iter().filter(|b| b.1 <= best + RIVAL).map(|b| b.0).collect();
        if rivals.iter().all(|&i| side(i).name == side(rivals[0]).name) {
            return None;
        }
        if !budget.take(TITLE_COST) {
            return None;
        }
        let line = self.reader.read_lines(img, &seen.card, text::TITLE, 0.036, 1).pop()?.text;
        read.push(line.clone());
        let like = |i: u32| text::same_title(&line, &self.index.names[side(i).title as usize]);
        let (i, much) = rivals.iter().map(|&i| (i, like(i))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        match self.titles.find(&line) {
            // The title of a card that is not among the look-alikes at all.
            Some((name, alike)) if alike > 0.85 && alike > much && self.index.printings(name).iter().any(|&i| self.difference(seen, i) <= MAYBE) => Some(name),
            _ => (much > 0.5).then(|| side(i).name),
        }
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
    fn which_printing(&self, img: &Rgb, seen: &Seen, part: &Shows, name: u32, mut read: Vec<String>, budget: &Budget) -> Option<Found> {
        let side = |i: u32| &self.index.sides[i as usize];
        let card = &seen.card;
        let mut close: Vec<(u32, u16)> = self.index.printings(name).iter().map(|&i| (i, self.difference(seen, i))).collect();
        close.sort_by_key(|c| c.1);
        let best = close.first()?.1;
        let white = if part.border { Self::white_border(img, card) } else { None };
        let mark = if part.copyright && close.iter().any(|c| c.1 <= best + TIE && side(c.0).flags & index::LIST != 0) { self.mark.look(img, card) } else { [0.0, 1.0, 0.0] };
        let symbol = part.symbol.then(|| symbols::map(img, card));
        let symbol = symbol.as_ref();
        // Reading is nine tenths of the work: the small print is read line by line, only while there is a doubt.
        let near = |modern: bool| close.iter().any(|c| c.1 <= best + TIE && (side(c.0).frame == 15) == modern);
        let (modern, old) = (near(true), near(false));
        let mut print = Print::default();
        let mut line = text::BottomLine::default();
        let (mut ranked, mut clues, mut share) = self.rank(&close, best, None, &print, white, mark, symbol);
        if modern && part.corner {
            // The lower line first: the set, and the language, which nothing else says.
            let lines = self.reader.lines(img, card, text::CORNER, 0.018, 2);
            for (k, l) in lines.into_iter().rev().enumerate() {
                if k > 0 && share > DECIDED {
                    break;
                }
                if !budget.take(1) {
                    break;
                }
                let Some(l) = self.reader.read_line(img, card, text::CORNER, l) else { continue };
                line.add(&[l.text.clone()], true);
                print.corner.push(l);
                (ranked, clues, share) = self.rank(&close, best, line.exact(&self.index, name), &print, white, mark, symbol);
            }
        }
        if old && share <= DECIDED && part.copyright {
            // From the bottom up: the last line usually has the year and the number.
            for l in self.reader.lines(img, card, text::COPYRIGHT, 0.018, 2).into_iter().rev() {
                if !budget.take(COPYRIGHT_COST) {
                    break;
                }
                let Some(l) = self.reader.read_line(img, card, text::COPYRIGHT, l) else { continue };
                let done = l.fits("Wiz") > -1.5;
                line.add(&[l.text.clone()], false);
                print.copyright.push(l);
                if done {
                    break;
                }
            }
            (ranked, clues, share) = self.rank(&close, best, line.exact(&self.index, name), &print, white, mark, symbol);
        }
        read.extend(print.corner.iter().chain(&print.copyright).map(|l| l.text.clone()));
        // The printing itself often says it: many exist in only one of the two.
        let top = side(ranked[0].1);
        let star = if part.corner && top.frame == 15 && top.year >= 2014 { self.star.look(img, card) } else { [0.0, 0.0, 1.0] };
        // On a dark or blurred line EN can look like ES: another language must be clearly likelier than English.
        let set = text::printed_set(&self.index, ranked[0].1);
        let says = |two: &str| print.corner.iter().map(|l| l.fits(&format!("{set}{two}"))).fold(-9.0, f32::max);
        let lang = line.lang.clone().map(|l| match text::LANGS.iter().find(|x| x.1 == l) {
            Some(x) if x.0 != "EN" && says("EN") > says(x.0) - FOREIGN => "en".into(),
            _ => l,
        });
        let foil = match (top.flags & index::HAS_NORMAL != 0, top.flags & index::HAS_FOIL != 0) {
            (false, true) => Some(true),
            (true, false) => Some(false),
            _ if star[0] > 0.6 => Some(true),
            _ if star[1] > 0.6 => Some(false),
            _ => None,
        };
        Some(Found {
            exact: share > EXACT && (ranked.len() > 1 || best <= ALONE),
            lang,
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
    fn rank(&self, close: &[(u32, u16)], best: u16, named: Option<u32>, print: &Print, white: Option<bool>, mark: [f32; 3], symbol: Option<&symbols::Map>) -> (Vec<(f32, u32)>, Vec<(u32, [f32; CLUES])>, f32) {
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
    fn clues(&self, i: u32, further: u16, print: &Print, white: Option<bool>, mark: [f32; 3], symbol: Option<&symbols::Map>) -> [f32; CLUES] {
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
        let (alike, blank) = match symbol.map_or(symbols::Says::Nothing, |m| self.symbols.says(m, &self.index, i)) {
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
