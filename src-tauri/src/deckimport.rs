//! The deck import's check and its update of a deck you already have (round 42).
//!
//! - `owned`: for one card, where its real copies are (boxes, other decks), for the check.
//! - `corrected`: a line whose name is not the name of the card it was matched to (Scryfall's
//!   fuzzy search, a set/number that is another card), shown in "Lines to check".
//! - `diff` / `apply_update`: a new version of a deck's list compared with the deck (cards added,
//!   taken out, unchanged), then applied: the list is replaced, nothing else moves, except the real
//!   copies of cards taken out, each going to the box chosen for it or staying in the deck.

use crate::decks;
use crate::error::Result;
use crate::import::DeckLine;
use crate::library;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Where the real copies of a card are, apart from the deck being imported into.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Owned {
    pub in_boxes: i64,
    pub in_decks: i64,
    /// Real copies already in the deck imported into (0 for a new deck).
    pub here: i64,
    /// The box holding most of them, else the deck; None when there is none.
    pub place: Option<String>,
}

pub fn owned(conn: &Connection, oracle_id: &str, deck: Option<i64>) -> Result<Owned> {
    let mut o = Owned::default();
    let mut st = conn.prepare(
        "SELECT l.id, l.kind, l.name, SUM(cp.qty) FROM copy cp
         JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
         WHERE p.oracle_id = ?1 AND NOT cp.is_proxy GROUP BY l.id ORDER BY l.kind = 'box' DESC, SUM(cp.qty) DESC, l.name",
    )?;
    let rows = st.query_map([oracle_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?;
    for row in rows {
        let (id, kind, name, qty) = row?;
        if Some(id) == deck {
            o.here += qty;
            continue;
        }
        if kind == "box" {
            o.in_boxes += qty;
        } else {
            o.in_decks += qty;
        }
        o.place.get_or_insert(name);
    }
    Ok(o)
}

/// The written name when it is not the matched card's ("Sakura Tribe Elder" for Sakura-Tribe
/// Elder). Case, a missing back face ("Delver of Secrets" for "… // Insectile Aberration") and
/// "Æ" do not count.
pub fn corrected(written: &str, card: &str) -> Option<String> {
    let norm = |s: &str| s.to_lowercase().replace('æ', "ae").replace(['\u{2019}', '\u{2018}'], "'");
    let (w, c) = (norm(written), norm(card));
    let front = c.split(" // ").next().unwrap_or(&c).to_string();
    (w != c && w != front).then(|| written.to_string())
}

/// One card of a list compared with the deck.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Change {
    pub oracle_id: String,
    pub name: String,
    pub scryfall_id: String,
    /// How many more (added) or fewer (taken out).
    pub qty: i64,
    pub board: String,
    /// Added: where the card is. Taken out: real copies of it in the deck.
    pub owned: Owned,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Diff {
    pub added: Vec<Change>,
    pub removed: Vec<Change>,
    /// Cards in both, counted once each copy.
    pub unchanged: i64,
}

/// Commander and main deck are one for the comparison (a card moved between them is unchanged);
/// the maybeboard is its own.
fn side(board: &str) -> &'static str {
    if board == "maybe" { "maybe" } else { "deck" }
}

/// The deck's list now: (oracle, side) → (qty, board, name, printing).
fn current(conn: &Connection, deck: i64) -> Result<BTreeMap<(String, &'static str), (i64, String, String, String)>> {
    let mut st = conn.prepare(
        "SELECT s.oracle_id, s.board, SUM(s.qty), c.name,
                COALESCE(MAX(s.preferred_printing), (SELECT MIN(p.scryfall_id) FROM printing p WHERE p.oracle_id = s.oracle_id))
         FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id WHERE s.deck_id = ?1 GROUP BY s.oracle_id, s.board",
    )?;
    let mut out: BTreeMap<(String, &'static str), (i64, String, String, String)> = BTreeMap::new();
    for row in st.query_map([deck], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?)))? {
        let (oracle, board, qty, name, printing) = row?;
        out.entry((oracle, side(&board))).and_modify(|e| e.0 += qty).or_insert((qty, board, name, printing));
    }
    Ok(out)
}

/// The list's cards: (oracle, side) → (qty, board, name, printing).
fn wanted(conn: &Connection, lines: &[(DeckLine, String)]) -> Result<BTreeMap<(String, &'static str), (i64, String, String, String)>> {
    let mut out: BTreeMap<(String, &'static str), (i64, String, String, String)> = BTreeMap::new();
    for (l, id) in lines {
        let (oracle, name): (String, String) = conn.query_row(
            "SELECT c.oracle_id, c.name FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let board = l.board.as_str();
        out.entry((oracle, side(board))).and_modify(|e| e.0 += l.qty).or_insert((l.qty, board.to_string(), name, id.clone()));
    }
    Ok(out)
}

pub fn diff(conn: &Connection, deck: i64, lines: &[(DeckLine, String)]) -> Result<Diff> {
    let now = current(conn, deck)?;
    let want = wanted(conn, lines)?;
    let mut d = Diff { added: Vec::new(), removed: Vec::new(), unchanged: 0 };
    for (key, (qty, board, name, printing)) in &want {
        let had = now.get(key).map(|e| e.0).unwrap_or(0);
        d.unchanged += had.min(*qty);
        if *qty > had {
            d.added.push(Change { oracle_id: key.0.clone(), name: name.clone(), scryfall_id: printing.clone(), qty: qty - had, board: board.clone(), owned: owned(conn, &key.0, Some(deck))? });
        }
    }
    for (key, (qty, board, name, printing)) in &now {
        let keep = want.get(key).map(|e| e.0).unwrap_or(0);
        if *qty > keep {
            let o = owned(conn, &key.0, Some(deck))?;
            d.removed.push(Change { oracle_id: key.0.clone(), name: name.clone(), scryfall_id: printing.clone(), qty: qty - keep, board: board.clone(), owned: o });
        }
    }
    d.added.sort_by(|a, b| a.name.cmp(&b.name));
    d.removed.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(d)
}

/// What to do with the real copies of a card taken out: a box, or None to leave them in the deck.
#[derive(Debug, Clone, Deserialize)]
pub struct Removed {
    pub oracle_id: String,
    pub to_box: Option<i64>,
}

/// Replaces the deck's list with the new one. Cards already in the deck keep the printing chosen
/// for them; copies do not move, except those of cards taken out sent to a box (as many as taken
/// out, real copies only).
pub fn apply_update(conn: &mut Connection, deck: i64, lines: &[(DeckLine, String)], removed: &[Removed]) -> Result<()> {
    let d = diff(conn, deck, lines)?;
    let name: String = conn.query_row("SELECT name FROM location WHERE id = ?1", [deck], |r| r.get(0))?;
    let before: BTreeMap<String, Option<String>> = {
        let mut st = conn.prepare("SELECT oracle_id, preferred_printing FROM deck_slot WHERE deck_id = ?1")?;
        st.query_map([deck], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?
    };
    library::replace_deck_with(conn, &name, lines, false)?;
    for (oracle, printing) in &before {
        if printing.is_some() {
            conn.execute("UPDATE deck_slot SET preferred_printing = ?3 WHERE deck_id = ?1 AND oracle_id = ?2", params![deck, oracle, printing])?;
        }
    }
    for r in removed {
        let (Some(to), Some(change)) = (r.to_box, d.removed.iter().find(|c| c.oracle_id == r.oracle_id)) else { continue };
        for _ in 0..change.qty.min(change.owned.here) {
            let copy: Option<i64> = conn
                .query_row(
                    "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                     WHERE cp.location_id = ?1 AND p.oracle_id = ?2 AND NOT cp.is_proxy ORDER BY cp.id LIMIT 1",
                    params![deck, r.oracle_id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(id) = copy else { break };
            decks::move_copy(conn, id, to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import::parse_deck;

    fn sample() -> Connection {
        let conn = db::open_in_memory().unwrap();
        for (o, n, p) in [("o-sol", "Sol Ring", "p-sol"), ("o-opt", "Opt", "p-opt"), ("o-elf", "Llanowar Elves", "p-elf"), ("o-atx", "Atraxa, Praetors' Voice", "p-atx")] {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana, keywords, game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
                params![o, n],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at) VALUES (?1, ?2, 'TST', 'TST', '1', 'common', 'en', '{}', 0)",
                params![p, o],
            )
            .unwrap();
        }
        conn
    }

    fn lines(conn: &Connection, text: &str) -> Vec<(DeckLine, String)> {
        parse_deck(text).lines.into_iter().map(|l| { let id = library::printing_by_name(conn, &l.name).unwrap().unwrap(); (l, id) }).collect()
    }

    #[test]
    fn names_corrected_or_not() {
        assert_eq!(corrected("Sakura Tribe Elder", "Sakura-Tribe Elder").as_deref(), Some("Sakura Tribe Elder"));
        assert_eq!(corrected("sol ring", "Sol Ring"), None);
        assert_eq!(corrected("Delver of Secrets", "Delver of Secrets // Insectile Aberration"), None);
        assert_eq!(corrected("Atraxa, Praetors\u{2019} Voice", "Atraxa, Praetors' Voice"), None);
    }

    #[test]
    fn update_a_built_deck() {
        let mut conn = sample();
        let (box_id, _) = library::replace_box(&mut conn, "Unsorted", &[]).unwrap();
        let old = lines(&conn, "Commander\n1 Atraxa, Praetors' Voice\n\nDeck\n1 Sol Ring\n2 Llanowar Elves\n");
        let deck = library::replace_deck_with(&mut conn, "Atraxa", &old, true).unwrap();

        // The new version: Opt added, one Elves out, Sol Ring and Atraxa unchanged.
        let new = lines(&conn, "Commander\n1 Atraxa, Praetors' Voice\n\nDeck\n1 Sol Ring\n1 Llanowar Elves\n1 Opt\n");
        let d = diff(&conn, deck, &new).unwrap();
        assert_eq!(d.unchanged, 3);
        assert_eq!(d.added.iter().map(|c| (c.name.as_str(), c.qty)).collect::<Vec<_>>(), [("Opt", 1)]);
        assert_eq!(d.removed.iter().map(|c| (c.name.as_str(), c.qty, c.owned.here)).collect::<Vec<_>>(), [("Llanowar Elves", 1, 2)]);

        // The Elf taken out goes to the box; the other stays.
        apply_update(&mut conn, deck, &new, &[Removed { oracle_id: "o-elf".into(), to_box: Some(box_id) }]).unwrap();
        let qty = |loc: i64, p: &str| -> i64 {
            conn.query_row("SELECT COALESCE(SUM(qty), 0) FROM copy WHERE location_id = ?1 AND scryfall_id = ?2", params![loc, p], |r| r.get(0)).unwrap()
        };
        assert_eq!((qty(deck, "p-elf"), qty(box_id, "p-elf")), (1, 1));
        assert_eq!(qty(deck, "p-sol"), 1, "unchanged cards keep their copies");
        let slots: i64 = conn.query_row("SELECT SUM(qty) FROM deck_slot WHERE deck_id = ?1", [deck], |r| r.get(0)).unwrap();
        assert_eq!(slots, 4);
        assert!(diff(&conn, deck, &new).unwrap().added.is_empty());
    }

    #[test]
    fn owned_places() {
        let mut conn = sample();
        let b = lines(&conn, "2 Sol Ring\n");
        library::replace_deck_with(&mut conn, "Other", &b, true).unwrap();
        let o = owned(&conn, "o-sol", None).unwrap();
        assert_eq!((o.in_boxes, o.in_decks, o.here, o.place.as_deref()), (0, 2, 0, Some("Other")));
        assert_eq!(owned(&conn, "o-opt", None).unwrap(), Owned::default());
    }
}
