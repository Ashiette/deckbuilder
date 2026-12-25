//! Making sense of what was read on a card: small, blurred print gives "O" for "0" or "l" for "1", so
//! nothing is taken literally: it is compared with what the possible printings would say.

use crate::index::{Index, plain_number};
use std::collections::HashMap;

/// Where the title is (x0, y0, x1, y1 from 0 to 1), all frames.
pub const TITLE: [f32; 4] = [0.055, 0.03, 0.80, 0.10];
/// The corner with number, set and language since 2015.
pub const CORNER: [f32; 4] = [0.055, 0.915, 0.24, 0.985];
/// The copyright line before 2015, with the number at its end since 1998.
pub const COPYRIGHT: [f32; 4] = [0.06, 0.915, 0.83, 0.968];

pub const LANGS: [(&str, &str); 11] = [
    ("EN", "en"), ("FR", "fr"), ("DE", "de"), ("IT", "it"), ("ES", "es"), ("SP", "es"), ("PT", "pt"),
    ("JP", "ja"), ("RU", "ru"), ("KR", "ko"), ("CS", "zhs"),
];

/// Letters and digits that look alike become one, for comparing.
fn blurred(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| match c.to_ascii_uppercase() {
            'O' | 'Q' | 'D' => '0',
            'I' | 'L' | 'J' => '1',
            'Z' => '2',
            'S' => '5',
            'G' => '6',
            'B' => '8',
            c => c,
        })
        .collect()
}

/// Digits read inside a word that is clearly a number, without the rarity letter next to it ("R0192").
fn digits(word: &str) -> Option<String> {
    let rarity = |c: char| matches!(c, 'C' | 'U' | 'R' | 'M' | 'S' | 'T' | 'L' | 'B' | 'P');
    let word = word.trim_matches(rarity);
    let real = word.chars().filter(|c| c.is_ascii_digit()).count();
    if real == 0 || real * 2 < word.len() {
        return None;
    }
    let fixed: String = word
        .chars()
        .map(|c| match c {
            'O' | 'o' | 'Q' | 'D' => '0',
            'I' | 'l' | 'i' | '|' => '1',
            'Z' | 'z' => '2',
            'S' | 's' => '5',
            'B' => '8',
            c => c,
        })
        .collect();
    Some(plain_number(&fixed))
}

/// What the bottom of the card says.
#[derive(Default, Debug, Clone)]
pub struct BottomLine {
    pub numbers: Vec<String>,
    /// The line with the set code, without the number's line.
    sets: String,
    pub year: Option<u16>,
    pub lang: Option<String>,
}

impl BottomLine {
    pub fn add(&mut self, texts: &[String], modern: bool) {
        if modern {
            for t in texts {
                let code = self.code(t);
                if !code {
                    // "R 0192", "168/269 U", "356 M": the number is before the "/".
                    for w in t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '/' || c == '|')) {
                        let first = w.split('/').next().unwrap_or("");
                        if let Some(n) = digits(first) {
                            self.numbers.push(n);
                        }
                    }
                }
            }
        } else {
            for t in texts {
                let b: Vec<char> = t.chars().collect();
                // "1993-2003": the last year is the printing's.
                for w in b.windows(4) {
                    let y: String = w.iter().collect();
                    if let Ok(y @ 1993..=2040) = y.parse::<u16>() {
                        self.year = Some(self.year.unwrap_or(0).max(y));
                    }
                }
                if let Some((before, _)) = t.rsplit_once('/') {
                    let n: String = before.chars().rev().take_while(|c| c.is_ascii_alphanumeric()).collect();
                    if let Some(n) = digits(&n.chars().rev().collect::<String>()) {
                        self.numbers.push(n);
                    }
                }
            }
        }
    }

    /// "SOC • EN JAMES RYMAN": set, separator, language. True if this line is that one.
    fn code(&mut self, t: &str) -> bool {
        let up = t.to_ascii_uppercase();
        let c: Vec<char> = up.chars().collect();
        for at in 2..c.len().saturating_sub(1).min(10) {
            let two: String = c[at..at + 2].iter().collect();
            let Some((_, lang)) = LANGS.iter().find(|l| l.0 == two) else { continue };
            // The language ends its word, and something separates it from the set.
            let ends = c.get(at + 2).is_none_or(|n| !n.is_ascii_alphabetic() || at + 2 < c.len());
            let before: String = c[..at].iter().collect();
            let code = before.trim_end_matches(|x: char| !x.is_ascii_alphanumeric());
            if ends && (2..=6).contains(&code.len()) {
                self.lang = Some(lang.to_string());
                self.sets = code.to_string();
                return true;
            }
        }
        // The separator is often lost: "S0CEN". Keep the line for comparing, unless it is a number.
        if !t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.split_whitespace().all(|w| digits(w).is_none()) && self.sets.is_empty() {
            self.sets = up;
            return true;
        }
        false
    }

    pub fn useful(&self) -> bool {
        !self.numbers.is_empty()
    }

    /// The printing of this card with the set and the number read, if both are clear.
    pub fn exact(&self, ix: &Index, name: u32) -> Option<u32> {
        let set = blurred(&self.sets);
        ix.printings(name).iter().copied().find(|&i| {
            let s = &ix.sides[i as usize];
            self.numbers.contains(&plain_number(&s.number)) && set.starts_with(&blurred(&ix.sets[s.set as usize].0))
        })
    }

    /// The printing with the set and the number read, whatever its name.
    pub fn any(&self, ix: &Index) -> Option<u32> {
        (3..=5).rev().filter_map(|n| ix.set_by_code(self.sets.get(..n)?)).find_map(|set| self.numbers.iter().find_map(|n| ix.by_set_number(set, n)))
    }

    /// How much a printing agrees with what was read, and whether its number or its set was.
    pub fn agreement(&self, ix: &Index, i: u32) -> (f32, bool) {
        let s = &ix.sides[i as usize];
        let own = printed_number(&s.number);
        let code = printed_set(ix, i);
        let mut score = 0.0;
        let number = self.numbers.contains(&plain_number(own));
        if number {
            score += 2.0;
        }
        let code = blurred(&code);
        let set = s.frame == 15 && code.len() >= 2 && blurred(&self.sets).starts_with(&code);
        if set {
            score += 2.0;
        }
        if let Some(y) = self.year {
            score += match (s.year as i32 - y as i32).abs() {
                0 => 1.0,
                1 => 0.4,
                _ => 0.0,
            };
        }
        (score, number || set)
    }
}

/// The number printed on the card: The List keeps the first printing's ("EXO-99"), and stamped promos
/// ("123p", "44s", "44★") the ordinary one.
pub fn printed_number(n: &str) -> &str {
    n.rsplit('-').next().unwrap_or(n).trim_end_matches(['p', 's', '★', '†'])
}

/// The set code printed on the card: "EXO" on The List's EXO-99, "WAR" on the promo set PWAR.
pub fn printed_set(ix: &Index, i: u32) -> String {
    let s = &ix.sides[i as usize];
    let code = &ix.sets[s.set as usize].0;
    if let Some((first, _)) = s.number.split_once('-') {
        return first.to_string();
    }
    match code.strip_prefix('P') {
        Some(c) if code.len() == 4 && ix.set_by_code(c).is_some() => c.to_string(),
        _ => code.clone(),
    }
}

/// Finding a card by its title, even badly read: by the groups of three letters it shares with each.
pub struct Titles {
    grams: HashMap<[u8; 3], Vec<u32>>,
    /// Position in the index's names, the title's letters, and the card's name.
    titles: Vec<(String, u32, usize)>,
}

fn letters(s: &str) -> String {
    s.chars().filter_map(plain).collect()
}

fn plain(c: char) -> Option<char> {
    Some(match c.to_lowercase().next()? {
        c @ ('a'..='z' | '0'..='9') => c,
        'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'ō' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        _ => return None,
    })
}

fn grams(s: &str) -> Vec<[u8; 3]> {
    let b = format!("^{s}$").into_bytes();
    let mut g: Vec<[u8; 3]> = b.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
    g.sort();
    g.dedup();
    g
}

/// 1 = the same letters, 0 = nothing in common.
pub fn alike(a: &str, b: &str) -> f32 {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diag + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diag = row[j + 1];
            row[j + 1] = next;
        }
    }
    1.0 - row[b.len()] as f32 / a.len().max(b.len()).max(1) as f32
}

/// How much a line that was read is this title (the mana cost can follow it).
pub fn same_title(line: &str, title: &str) -> f32 {
    let (line, title) = (letters(line), letters(title));
    let start: String = line.chars().take(title.len()).collect();
    let end = if line.len() <= title.len() + 4 { alike(&start, &title) - 0.04 } else { 0.0 };
    alike(&line, &title).max(end)
}

impl Titles {
    pub fn new(ix: &Index) -> Titles {
        let mut seen = std::collections::HashSet::new();
        let mut t = Titles { grams: HashMap::new(), titles: Vec::new() };
        for s in &ix.sides {
            if !seen.insert((s.title, s.name)) {
                continue;
            }
            let title = letters(&ix.names[s.title as usize]);
            for g in grams(&title) {
                t.grams.entry(g).or_default().push(t.titles.len() as u32);
            }
            t.titles.push((title, s.name, ix.names[s.name as usize].len()));
        }
        t
    }

    /// The cards whose title starts with this text; its last letter may be cut in two.
    pub fn starting(&self, text: &str) -> Vec<u32> {
        let mut text = letters(text);
        text.pop();
        if text.len() < 4 {
            return Vec::new();
        }
        let mut all: Vec<u32> = self.titles.iter().filter(|t| t.0.starts_with(&text)).map(|t| t.1).collect();
        all.sort();
        all.dedup();
        all
    }

    /// The card whose title is the closest to this text, and how alike they are.
    pub fn find(&self, text: &str) -> Option<(u32, f32)> {
        let text = letters(text);
        if text.len() < 3 {
            return None;
        }
        let mut hits: HashMap<u32, u16> = HashMap::new();
        for g in grams(&text) {
            for &t in self.grams.get(&g).into_iter().flatten() {
                *hits.entry(t).or_default() += 1;
            }
        }
        let mut top: Vec<(u32, u16)> = hits.into_iter().collect();
        top.sort_by_key(|h| (std::cmp::Reverse(h.1), h.0));
        top.truncate(60);
        let score = |t: u32| {
            let title = &self.titles[t as usize].0;
            // The mana cost next to the title is sometimes read as letters: compare the start too.
            let start = if text.len() <= title.len() + 4 { &text[..text.len().min(title.len())] } else { &text };
            alike(&text, title).max(alike(start, title) - 0.04)
        };
        // "Swamp" is the land, not the token "Swamp // Swamp": among equals, the shortest name.
        let best = top.iter().map(|&(t, _)| (t, score(t))).max_by(|a, b| a.1.total_cmp(&b.1).then(self.titles[b.0 as usize].2.cmp(&self.titles[a.0 as usize].2)))?;
        (best.1 >= 0.7).then(|| (self.titles[best.0 as usize].1, best.1))
    }
}
