//! The index: every paper printing, its fingerprint and what is printed on it. One file, read at start.
//! It holds no picture: a fingerprint is 32 bytes and cannot be turned back into one.

use crate::fingerprint::{BYTES, Matcher};
use std::collections::HashMap;
use std::io::{Read, Write};

const MAGIC: &[u8; 8] = b"KHSCAN01";

/// One side of one printing.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// Scryfall's identifier of the printing.
    pub id: [u8; 16],
    pub print: [u8; BYTES],
    /// Position in `names`: the card's name, and the name printed on this side.
    pub name: u32,
    pub title: u32,
    /// Position in `sets`.
    pub set: u16,
    pub number: String,
    /// Year of release.
    pub year: u16,
    /// 93, 97, 3 (2003), 15 (2015), 0 (future).
    pub frame: u8,
    pub flags: u8,
}
pub const BACK: u8 = 1;
pub const TOKEN: u8 = 2;
pub const WHITE_BORDER: u8 = 4;
/// Not sold in ordinary boosters or decks: promos and The List, less likely when nothing else decides.
pub const PROMO: u8 = 8;
/// The List: an earlier printing with a small planeswalker mark at the bottom left.
pub const LIST: u8 = 64;
/// Collectors' Edition, Summer Magic, World Championship decks…: hardly anyone has one.
pub const RARE: u8 = 128;
/// Never exists without foil / always exists in foil.
pub const HAS_NORMAL: u8 = 16;
pub const HAS_FOIL: u8 = 32;

#[derive(Default)]
pub struct Index {
    /// Day the card list is from, 2026-12-24.
    pub date: String,
    pub names: Vec<String>,
    /// Set code and name.
    pub sets: Vec<(String, String)>,
    pub sides: Vec<Side>,
    /// The sides' fingerprints one after the other: quicker to go through.
    prints: Vec<u8>,
    by_number: HashMap<(u16, String), u32>,
    by_name: HashMap<u32, Vec<u32>>,
    set_codes: HashMap<String, u16>,
}

fn put(out: &mut Vec<u8>, s: &str) {
    let b = &s.as_bytes()[..s.len().min(255)];
    out.push(b.len() as u8);
    out.extend(b);
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("the card index is cut short".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|e| e.to_string())
    }
}

/// "0067" and "67" are the same number; letters and ★ after it are kept.
pub fn plain_number(n: &str) -> String {
    let t = n.trim_start_matches('0');
    if t.is_empty() { "0".into() } else { t.to_ascii_uppercase() }
}

impl Index {
    pub fn new(date: String, names: Vec<String>, sets: Vec<(String, String)>, sides: Vec<Side>) -> Index {
        let mut ix = Index { date, names, sets, sides, ..Default::default() };
        ix.link();
        ix
    }

    fn link(&mut self) {
        self.prints = self.sides.iter().flat_map(|s| s.print).collect();
        for (i, s) in self.sides.iter().enumerate() {
            if s.flags & BACK == 0 {
                self.by_number.insert((s.set, plain_number(&s.number)), i as u32);
            }
            self.by_name.entry(s.name).or_default().push(i as u32);
        }
        self.set_codes = self.sets.iter().enumerate().map(|(i, s)| (s.0.to_ascii_uppercase(), i as u16)).collect();
    }

    pub fn write(&self) -> Vec<u8> {
        let mut text = Vec::new();
        put(&mut text, &self.date);
        text.extend((self.names.len() as u32).to_le_bytes());
        self.names.iter().for_each(|n| put(&mut text, n));
        text.extend((self.sets.len() as u32).to_le_bytes());
        for (code, name) in &self.sets {
            put(&mut text, code);
            put(&mut text, name);
        }
        text.extend((self.sides.len() as u32).to_le_bytes());
        // Column by column: packs better.
        self.sides.iter().for_each(|s| text.extend(s.name.to_le_bytes()));
        self.sides.iter().for_each(|s| text.extend(s.title.to_le_bytes()));
        self.sides.iter().for_each(|s| text.extend(s.set.to_le_bytes()));
        self.sides.iter().for_each(|s| text.extend(s.year.to_le_bytes()));
        self.sides.iter().for_each(|s| text.push(s.frame));
        self.sides.iter().for_each(|s| text.push(s.flags));
        self.sides.iter().for_each(|s| put(&mut text, &s.number));
        self.sides.iter().for_each(|s| text.extend(s.id));
        self.sides.iter().for_each(|s| text.extend(s.print));
        let mut z = flate2::write::ZlibEncoder::new(MAGIC.to_vec(), flate2::Compression::best());
        z.write_all(&text).expect("writing to memory");
        z.finish().expect("writing to memory")
    }

    pub fn read(bytes: &[u8]) -> Result<Index, String> {
        let packed = bytes.strip_prefix(MAGIC).ok_or("not a card index, or one from another version")?;
        let mut text = Vec::new();
        flate2::read::ZlibDecoder::new(packed).read_to_end(&mut text).map_err(|e| e.to_string())?;
        let mut r = Reader(&text);
        let date = r.str()?;
        let n = r.u32()?;
        let names = (0..n).map(|_| r.str()).collect::<Result<Vec<_>, _>>()?;
        let n = r.u32()?;
        let sets = (0..n).map(|_| Ok((r.str()?, r.str()?))).collect::<Result<Vec<_>, String>>()?;
        let n = r.u32()? as usize;
        let name = (0..n).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        let title = (0..n).map(|_| r.u32()).collect::<Result<Vec<_>, _>>()?;
        let set = (0..n).map(|_| r.u16()).collect::<Result<Vec<_>, _>>()?;
        let year = (0..n).map(|_| r.u16()).collect::<Result<Vec<_>, _>>()?;
        let frame = r.take(n)?;
        let flags = r.take(n)?;
        let number = (0..n).map(|_| r.str()).collect::<Result<Vec<_>, _>>()?;
        let ids = r.take(n * 16)?;
        let prints = r.take(n * BYTES)?;
        let mut sides = Vec::with_capacity(n);
        for (i, number) in number.into_iter().enumerate() {
            if name[i] as usize >= names.len() || title[i] as usize >= names.len() || set[i] as usize >= sets.len() {
                return Err("the card index is damaged".into());
            }
            sides.push(Side {
                id: ids[i * 16..i * 16 + 16].try_into().unwrap(),
                print: prints[i * BYTES..(i + 1) * BYTES].try_into().unwrap(),
                name: name[i],
                title: title[i],
                set: set[i],
                number,
                year: year[i],
                frame: frame[i],
                flags: flags[i],
            });
        }
        Ok(Index::new(date, names, sets, sides))
    }

    /// The closest sides, best first: (position, how different). The art counts most.
    /// A quick count of the differing bits picks a few thousand, which are then compared with care.
    pub fn closest(&self, m: &Matcher, n: usize) -> Vec<(u32, u16)> {
        const CARE: usize = 2500;
        let count = self.counts(m.bits());
        let mut hist = [0usize; 1300];
        count.iter().for_each(|&c| hist[c as usize] += 1);
        let mut kept = 0;
        let limit_count = hist.iter().position(|&h| { kept += h; kept >= CARE }).unwrap_or(hist.len()) as u16;
        let mut best: Vec<(u32, u16)> = Vec::with_capacity(n + 1);
        let mut limit = u16::MAX;
        for (i, _) in count.iter().enumerate().filter(|(_, c)| **c <= limit_count) {
            let d = m.within(&self.prints[i * BYTES..(i + 1) * BYTES], limit);
            if d < limit {
                let at = best.partition_point(|b| b.1 <= d);
                best.insert(at, (i as u32, d));
                best.truncate(n);
                if best.len() == n {
                    limit = best[n - 1].1;
                }
            }
        }
        best
    }

    /// Differing bits of every side (art three, whole card two).
    fn counts(&self, bits: &[u8; BYTES]) -> Vec<u16> {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("popcnt") {
            #[target_feature(enable = "popcnt")]
            unsafe fn quick(prints: &[u8], bits: &[u8; BYTES]) -> Vec<u16> {
                count_bits(prints, bits)
            }
            return unsafe { quick(&self.prints, bits) };
        }
        count_bits(&self.prints, bits)
    }

    /// Every side of the cards with this name.
    pub fn printings(&self, name: u32) -> &[u32] {
        self.by_name.get(&name).map_or(&[], |v| v)
    }

    pub fn set_by_code(&self, code: &str) -> Option<u16> {
        self.set_codes.get(&code.to_ascii_uppercase()).copied()
    }

    pub fn by_set_number(&self, set: u16, number: &str) -> Option<u32> {
        self.by_number.get(&(set, plain_number(number))).copied()
    }
}

/// The art counts a little more than the whole card.
pub fn mix((art, card): (u16, u16)) -> u16 {
    ((art as u32 * 6 + card as u32 * 4) / 10) as u16
}

/// Scryfall's identifier, written the usual way.
pub fn uuid(id: &[u8; 16]) -> String {
    let h: String = id.iter().map(|b| format!("{b:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

pub fn parse_uuid(s: &str) -> Option<[u8; 16]> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    if h.len() != 32 || !h.is_ascii() {
        return None;
    }
    let mut id = [0; 16];
    for (i, b) in id.iter_mut().enumerate() {
        *b = u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(id)
}

/// Makes an index from Scryfall's card objects (also used to add new cards to an existing one).
pub struct Builder {
    index: Index,
    names: HashMap<String, u32>,
    sets: HashMap<String, u16>,
    known: std::collections::HashSet<([u8; 16], bool)>,
}

impl Builder {
    pub fn new(index: Index) -> Builder {
        Builder {
            names: index.names.iter().enumerate().map(|(i, n)| (n.clone(), i as u32)).collect(),
            sets: index.sets.iter().enumerate().map(|(i, s)| (s.0.clone(), i as u16)).collect(),
            known: index.sides.iter().map(|s| (s.id, s.flags & BACK != 0)).collect(),
            index,
        }
    }

    fn name(&mut self, s: &str) -> u32 {
        *self.names.entry(s.to_string()).or_insert_with(|| {
            self.index.names.push(s.to_string());
            self.index.names.len() as u32 - 1
        })
    }

    /// The sides of a card not in the index yet, each with the address of its small picture. They are not
    /// added: give them their fingerprint, then `push`. Nothing for what is not a paper game piece.
    pub fn sides(&mut self, c: &serde_json::Value) -> Vec<(Side, String)> {
        let s = |k: &str| c[k].as_str().unwrap_or("");
        let has = |k: &str, v: &str| c[k].as_array().is_some_and(|l| l.iter().any(|x| x == v));
        if !has("games", "paper")
            || c["oversized"] == true
            || matches!(s("image_status"), "placeholder" | "missing")
            || matches!(s("layout"), "art_series" | "vanguard" | "planar" | "scheme" | "front_card" | "host" | "augment")
        {
            return Vec::new();
        }
        let Some(id) = parse_uuid(s("id")) else { return Vec::new() };
        let faces: Vec<&serde_json::Value> = if c["image_uris"].is_object() {
            vec![c]
        } else {
            c["card_faces"].as_array().into_iter().flatten().filter(|f| f["image_uris"].is_object()).take(2).collect()
        };
        if faces.is_empty() || self.known.contains(&(id, false)) {
            return Vec::new();
        }
        let code = s("set").to_ascii_uppercase();
        let set = *self.sets.entry(code.clone()).or_insert_with(|| {
            self.index.sets.push((code, s("set_name").into()));
            self.index.sets.len() as u16 - 1
        });
        let mut flags = 0;
        let mut on = |yes: bool, f: u8| if yes { flags |= f };
        on(s("layout").contains("token") || s("layout") == "emblem" || s("type_line").starts_with("Token"), TOKEN);
        on(s("border_color") == "white", WHITE_BORDER);
        on(c["promo"] == true || matches!(s("set"), "plst" | "mb1" | "sld"), PROMO);
        on(s("set") == "plst", LIST);
        on(s("set_type") == "memorabilia" || s("set") == "sum", RARE);
        on(has("finishes", "nonfoil"), HAS_NORMAL);
        on(has("finishes", "foil") || has("finishes", "etched"), HAS_FOIL);
        let mut out = Vec::new();
        for (i, f) in faces.iter().enumerate() {
            let title = f["name"].as_str().unwrap_or("").split(" // ").next().unwrap_or("").to_string();
            let side = Side {
                id,
                print: [0; BYTES],
                name: self.name(s("name")),
                title: self.name(&title),
                set,
                number: s("collector_number").into(),
                year: s("released_at").get(..4).and_then(|y| y.parse().ok()).unwrap_or(0),
                frame: match s("frame") {
                    "1993" => 93,
                    "1997" => 97,
                    "2003" => 3,
                    "2015" => 15,
                    _ => 0,
                },
                flags: flags | if i > 0 { BACK } else { 0 },
            };
            out.push((side, f["image_uris"]["small"].as_str().unwrap_or("").to_string()));
        }
        out
    }

    pub fn push(&mut self, side: Side) {
        self.known.insert((side.id, side.flags & BACK != 0));
        self.index.sides.push(side);
    }

    /// The finished index, dated.
    pub fn finish(self, date: String) -> Index {
        Index::new(date, self.index.names, self.index.sets, self.index.sides)
    }
}

#[inline(always)]
fn count_bits(prints: &[u8], bits: &[u8; BYTES]) -> Vec<u16> {
    let word = |b: &[u8], i: usize| u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
    let own: [u64; 4] = std::array::from_fn(|i| word(bits, i));
    let one = |p: &[u8]| {
        let d = |i: usize| (word(p, i) ^ own[i]).count_ones();
        ((d(0) + d(1)) * 3 + (d(2) + d(3)) * 2) as u16
    };
    prints.chunks_exact(BYTES).map(one).collect()
}
