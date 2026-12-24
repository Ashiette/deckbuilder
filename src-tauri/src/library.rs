//! Storage boxes, decks and physical copies in the database.

use crate::db::now;
use crate::error::{Error, Result};
use crate::import::{CsvRow, DeckLine};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

// ---------- Finding printings already in the database ----------

pub fn has_printing(conn: &Connection, scryfall_id: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM printing WHERE scryfall_id = ?1", [scryfall_id], |_| Ok(()))
        .optional()?
        .is_some())
}

/// Tokens, emblems and art cards: scanned by mistake now and then, never kept in the collection.
pub fn is_token_printing(conn: &Connection, scryfall_id: &str) -> Result<bool> {
    Ok(conn
        .query_row(
            "SELECT c.layout IN ('token', 'double_faced_token', 'emblem', 'art_series')
             FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [scryfall_id],
            |r| r.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

pub fn printing_by_set_number(conn: &Connection, set: &str, number: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT scryfall_id FROM printing WHERE set_code = ?1 AND collector_number = ?2
             ORDER BY lang = 'en' DESC LIMIT 1",
            params![set.to_uppercase(), number],
            |r| r.get(0),
        )
        .optional()?)
}

/// A printing of the card with this name ("A // B" or just the front face "A").
/// English printings come first, then the one stored first.
pub fn printing_by_name(conn: &Connection, name: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT p.scryfall_id FROM card c JOIN printing p ON p.oracle_id = c.oracle_id
             WHERE (lower(c.name) = lower(?1) OR lower(c.name) LIKE lower(?1) || ' // %')
               AND c.layout NOT IN ('token', 'double_faced_token', 'emblem')
             ORDER BY lower(c.name) = lower(?1) DESC, p.lang = 'en' DESC, p.rowid LIMIT 1",
            [name],
            |r| r.get(0),
        )
        .optional()?)
}

// ---------- Locations ----------

#[derive(Debug, Clone, Serialize)]
pub struct LocationSummary {
    pub id: i64,
    pub name: String,
    pub kind: String,
    /// Total number of cards (sum of quantities).
    pub cards: i64,
    /// Number of different printings.
    pub entries: i64,
    pub proxies: i64,
    /// Commander names, for decks.
    pub commanders: Vec<String>,
}

pub fn list_locations(conn: &Connection) -> Result<Vec<LocationSummary>> {
    let mut st = conn.prepare(
        "SELECT l.id, l.name, l.kind,
                COALESCE(SUM(c.qty), 0), COUNT(c.id), COALESCE(SUM(CASE WHEN c.is_proxy THEN c.qty END), 0)
         FROM location l LEFT JOIN copy c ON c.location_id = l.id
         GROUP BY l.id ORDER BY l.kind, l.name COLLATE NOCASE",
    )?;
    let mut list = st
        .query_map([], |r| {
            Ok(LocationSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                cards: r.get(3)?,
                entries: r.get(4)?,
                proxies: r.get(5)?,
                commanders: Vec::new(),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut cmd = conn.prepare(
        "SELECT c.name FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         WHERE s.deck_id = ?1 AND s.board = 'commander' ORDER BY c.name",
    )?;
    for loc in list.iter_mut().filter(|l| l.kind == "deck") {
        loc.commanders = cmd
            .query_map([loc.id], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
    }
    Ok(list)
}

pub fn location_id(conn: &Connection, kind: &str, name: &str) -> Result<Option<i64>> {
    Ok(conn
        .query_row("SELECT id FROM location WHERE kind = ?1 AND name = ?2", params![kind, name], |r| r.get(0))
        .optional()?)
}

fn get_or_create_location(tx: &Transaction, kind: &str, name: &str) -> Result<i64> {
    if let Some(id) = location_id(tx, kind, name)? {
        return Ok(id);
    }
    tx.execute(
        "INSERT INTO location (name, kind, created_at) VALUES (?1, ?2, ?3)",
        params![name, kind, now()],
    )?;
    Ok(tx.last_insert_rowid())
}

pub fn delete_location(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM location WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- Storage boxes ----------

/// What makes two copies "the same" when comparing a box before and after an import.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct CopyKey {
    scryfall_id: String,
    finish: String,
    lang: Option<String>,
    condition: Option<String>,
    is_proxy: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffLine {
    pub name: String,
    pub set_code: String,
    pub collector_number: String,
    pub finish: String,
    pub before: i64,
    pub after: i64,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct BoxDiff {
    pub added: Vec<DiffLine>,
    pub removed: Vec<DiffLine>,
    pub changed: Vec<DiffLine>,
}

fn box_contents(conn: &Connection, location: i64) -> Result<BTreeMap<CopyKey, i64>> {
    let mut st = conn.prepare(
        "SELECT scryfall_id, finish, lang, condition, is_proxy, qty FROM copy WHERE location_id = ?1",
    )?;
    let mut map = BTreeMap::new();
    for row in st.query_map([location], |r| {
        Ok((
            CopyKey { scryfall_id: r.get(0)?, finish: r.get(1)?, lang: r.get(2)?, condition: r.get(3)?, is_proxy: r.get(4)? },
            r.get::<_, i64>(5)?,
        ))
    })? {
        let (k, q) = row?;
        *map.entry(k).or_insert(0) += q;
    }
    Ok(map)
}

fn key_of(r: &CsvRow) -> CopyKey {
    CopyKey {
        scryfall_id: r.scryfall_id.clone(),
        finish: r.finish.clone(),
        lang: r.lang.clone(),
        condition: r.condition.clone(),
        is_proxy: r.is_proxy,
    }
}

/// Compares a box's current contents with the rows of a new CSV.
pub fn diff_box(conn: &Connection, name: &str, rows: &[CsvRow]) -> Result<BoxDiff> {
    let before = match location_id(conn, "box", name)? {
        Some(id) => box_contents(conn, id)?,
        None => BTreeMap::new(),
    };
    let mut after: BTreeMap<CopyKey, i64> = BTreeMap::new();
    for r in rows {
        *after.entry(key_of(r)).or_insert(0) += r.qty;
    }
    let mut diff = BoxDiff::default();
    let describe = |k: &CopyKey, b: i64, a: i64| -> Result<DiffLine> {
        let (name, set_code, collector_number) = conn
            .query_row(
                "SELECT c.name, p.set_code, p.collector_number FROM printing p
                 JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
                [&k.scryfall_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .unwrap_or_else(|| (k.scryfall_id.clone(), String::new(), String::new()));
        Ok(DiffLine { name, set_code, collector_number, finish: k.finish.clone(), before: b, after: a })
    };
    for (k, &a) in &after {
        match before.get(k) {
            None => diff.added.push(describe(k, 0, a)?),
            Some(&b) if b != a => diff.changed.push(describe(k, b, a)?),
            _ => {}
        }
    }
    for (k, &b) in &before {
        if !after.contains_key(k) {
            diff.removed.push(describe(k, b, 0)?);
        }
    }
    Ok(diff)
}

/// Replaces a box's contents with the CSV rows. Rows whose printing is unknown are skipped.
/// Returns the box's id and the number of rows skipped.
pub fn replace_box(conn: &mut Connection, name: &str, rows: &[CsvRow]) -> Result<(i64, usize)> {
    let tx = conn.transaction()?;
    let id = get_or_create_location(&tx, "box", name)?;
    tx.execute("DELETE FROM copy WHERE location_id = ?1", [id])?;
    let mut skipped = 0;
    for r in rows {
        if !has_printing(&tx, &r.scryfall_id)? {
            skipped += 1;
            continue;
        }
        tx.execute(
            "INSERT INTO copy (scryfall_id, location_id, qty, finish, condition, lang, is_proxy, purchase_price, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![r.scryfall_id, id, r.qty, r.finish, r.condition, r.lang, r.is_proxy, r.purchase_price, r.added_at],
        )?;
    }
    tx.commit()?;
    Ok((id, skipped))
}

/// "+ Add cards" (Collection): copies recorded in a box, chosen (`box_id`) or new (`new_box`, made
/// if no box has that name). Items: (printing, copies, foil). A copy already there with the same
/// printing and finish just counts more. Returns the box and the copies added.
pub fn add_to_box(conn: &mut Connection, box_id: Option<i64>, new_box: Option<&str>, items: &[(String, i64, bool)]) -> Result<(i64, i64)> {
    let items: Vec<NewCopy> = items.iter().map(|(id, qty, foil)| NewCopy { scryfall_id: id.clone(), qty: *qty, foil: *foil, lang: None }).collect();
    add_copies(conn, box_id, new_box, &items)
}

/// Copies to record. `lang`: the card's language when it is not English ("fr").
#[derive(Debug, Clone, serde::Deserialize)]
pub struct NewCopy {
    pub scryfall_id: String,
    pub qty: i64,
    pub foil: bool,
    pub lang: Option<String>,
}

/// The same with each card's language (the scanner reads it).
pub fn add_copies(conn: &mut Connection, box_id: Option<i64>, new_box: Option<&str>, items: &[NewCopy]) -> Result<(i64, i64)> {
    let tx = conn.transaction()?;
    let id = match (box_id, new_box.map(str::trim).filter(|n| !n.is_empty())) {
        (_, Some(name)) => get_or_create_location(&tx, "box", name)?,
        (Some(id), None) => {
            let kind: Option<String> = tx.query_row("SELECT kind FROM location WHERE id = ?1", [id], |r| r.get(0)).optional()?;
            if kind.as_deref() != Some("box") {
                return Err(Error::Other(crate::i18n::tr("cards are added to a box").into()));
            }
            id
        }
        (None, None) => return Err(Error::Other(crate::i18n::tr("choose a box").into())),
    };
    let mut added = 0;
    for NewCopy { scryfall_id: sid, qty, foil, lang } in items.iter().filter(|i| i.qty > 0) {
        let lang = lang.as_deref().filter(|l| *l != "en");
        if !has_printing(&tx, sid)? {
            return Err(Error::Other(crate::i18n::tr("a card is not in the database yet: search for it again").into()));
        }
        let finish = if *foil { "foil" } else { "normal" };
        let same: Option<i64> = tx
            .query_row(
                "SELECT id FROM copy WHERE location_id = ?1 AND scryfall_id = ?2 AND finish = ?3
                   AND condition IS NULL AND (lang IS ?4 OR (?4 IS NULL AND lang = 'en')) AND NOT is_proxy LIMIT 1",
                params![id, sid, finish, lang],
                |r| r.get(0),
            )
            .optional()?;
        match same {
            Some(c) => tx.execute("UPDATE copy SET qty = qty + ?1 WHERE id = ?2", params![qty, c])?,
            None => tx.execute(
                // The date as ManaBox writes it (2026-12-09T11:33:40.531Z).
                "INSERT INTO copy (scryfall_id, location_id, qty, finish, lang, is_proxy, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
                params![sid, id, qty, finish, lang],
            )?,
        };
        added += qty;
    }
    tx.commit()?;
    Ok((id, added))
}

// ---------- Decks ----------

/// Replaces a deck (its slots and the copies it holds) with a parsed decklist.
/// Each line comes with the printing it was matched to; unmatched lines are left out.
/// Cards of this deck lose their "already sorted out" mark, since the deck changed.
pub fn replace_deck(conn: &mut Connection, name: &str, lines: &[(DeckLine, String)]) -> Result<i64> {
    replace_deck_with(conn, name, lines, true)
}

/// `physical`: the cards are in the deck (a ManaBox list of a real deck), so a copy is recorded
/// for each line. Otherwise the list is a plan (EDHREC...): only the slots are recorded, the copies
/// already in the deck stay, and each card shows where it is (box, other deck, missing).
pub fn replace_deck_with(conn: &mut Connection, name: &str, lines: &[(DeckLine, String)], physical: bool) -> Result<i64> {
    let tx = conn.transaction()?;
    let id = get_or_create_location(&tx, "deck", name)?;
    if physical {
        tx.execute("DELETE FROM copy WHERE location_id = ?1", [id])?;
    }
    tx.execute("DELETE FROM deck_slot WHERE deck_id = ?1", [id])?;
    tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [id])?;

    // One slot per card and board, even if the list names several printings of it.
    let mut slots: BTreeMap<(String, &'static str), (i64, String)> = BTreeMap::new();
    for (l, scryfall_id) in lines {
        let oracle: String =
            tx.query_row("SELECT oracle_id FROM printing WHERE scryfall_id = ?1", [scryfall_id], |r| r.get(0))?;
        slots
            .entry((oracle, l.board.as_str()))
            .and_modify(|s| s.0 += l.qty)
            .or_insert((l.qty, scryfall_id.clone()));
        if physical {
            tx.execute(
                "INSERT INTO copy (scryfall_id, location_id, qty, finish) VALUES (?1, ?2, ?3, ?4)",
                params![scryfall_id, id, l.qty, l.finish],
            )?;
        }
    }
    for ((oracle, board), (qty, printing)) in &slots {
        tx.execute(
            "INSERT INTO deck_slot (deck_id, oracle_id, qty, board, preferred_printing) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, oracle, qty, board, printing],
        )?;
        tx.execute("DELETE FROM reconciled WHERE oracle_id = ?1", [oracle])?;
    }
    tx.commit()?;
    Ok(id)
}

// ---------- Cards shared between decks ----------

#[derive(Debug, Clone, Serialize)]
pub struct DeckHolding {
    pub deck_id: i64,
    pub deck_name: String,
    /// Real copies of the card in this deck.
    pub real: i64,
    pub proxies: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SharedCard {
    pub oracle_id: String,
    pub name: String,
    /// A printing to show as the thumbnail.
    pub scryfall_id: String,
    /// Real copies sitting in storage boxes.
    pub in_boxes: i64,
    pub decks: Vec<DeckHolding>,
}

/// Cards (basic lands excepted) held by two decks or more and not sorted out yet.
pub fn shared_cards(conn: &Connection) -> Result<Vec<SharedCard>> {
    let mut st = conn.prepare(
        "SELECT c.oracle_id, c.name, MIN(p.scryfall_id), l.id, l.name,
                SUM(CASE WHEN cp.is_proxy THEN 0 ELSE cp.qty END),
                SUM(CASE WHEN cp.is_proxy THEN cp.qty ELSE 0 END)
         FROM copy cp
         JOIN printing p ON p.scryfall_id = cp.scryfall_id
         JOIN card c ON c.oracle_id = p.oracle_id
         JOIN location l ON l.id = cp.location_id
         WHERE l.kind = 'deck' AND c.type_line NOT LIKE 'Basic %'
           AND c.oracle_id NOT IN (SELECT oracle_id FROM reconciled)
         GROUP BY c.oracle_id, l.id
         ORDER BY c.name, l.name COLLATE NOCASE",
    )?;
    let mut by_card: BTreeMap<String, SharedCard> = BTreeMap::new();
    for row in st.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            DeckHolding { deck_id: r.get(3)?, deck_name: r.get(4)?, real: r.get(5)?, proxies: r.get(6)? },
        ))
    })? {
        let (oracle, name, sid, holding) = row?;
        by_card
            .entry(oracle.clone())
            .or_insert_with(|| SharedCard { oracle_id: oracle, name, scryfall_id: sid, in_boxes: 0, decks: Vec::new() })
            .decks
            .push(holding);
    }
    let mut list: Vec<SharedCard> = by_card.into_values().filter(|c| c.decks.len() > 1).collect();
    let mut boxes = conn.prepare(
        "SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp
         JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
         WHERE p.oracle_id = ?1 AND l.kind = 'box' AND NOT cp.is_proxy",
    )?;
    for c in &mut list {
        c.in_boxes = boxes.query_row([&c.oracle_id], |r| r.get(0))?;
    }
    list.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(list)
}

/// What is physically in one deck for a shared card.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Holding {
    /// The real card is in this deck.
    Real,
    /// A proxy stands in for it.
    Proxy,
    /// Nothing: the card is in another deck.
    Absent,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeckDecision {
    pub deck_id: i64,
    pub holding: Holding,
}

/// Records where a shared card really is, then marks it as sorted out.
pub fn resolve_shared(conn: &mut Connection, oracle_id: &str, decisions: &[DeckDecision]) -> Result<()> {
    let tx = conn.transaction()?;
    for d in decisions {
        let copies = "id IN (SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                       WHERE cp.location_id = ?1 AND p.oracle_id = ?2)";
        match d.holding {
            Holding::Real => tx.execute(&format!("UPDATE copy SET is_proxy = 0 WHERE {copies}"), params![d.deck_id, oracle_id])?,
            Holding::Proxy => tx.execute(&format!("UPDATE copy SET is_proxy = 1 WHERE {copies}"), params![d.deck_id, oracle_id])?,
            Holding::Absent => tx.execute(&format!("DELETE FROM copy WHERE {copies}"), params![d.deck_id, oracle_id])?,
        };
    }
    tx.execute(
        "INSERT INTO reconciled (oracle_id, at) VALUES (?1, ?2)
         ON CONFLICT(oracle_id) DO UPDATE SET at = excluded.at",
        params![oracle_id, now()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Number of shared cards still to sort out.
pub fn shared_count(conn: &Connection) -> Result<usize> {
    Ok(shared_cards(conn)?.len())
}

/// Checks a name typed for a box or deck.
pub fn clean_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::Other(crate::i18n::tr("the name is empty").into()));
    }
    Ok(n.to_string())
}

/// Totals per kind of location, for the home screen.
pub fn totals(conn: &Connection) -> Result<HashMap<String, i64>> {
    let mut st = conn.prepare(
        "SELECT l.kind, COALESCE(SUM(c.qty), 0) FROM location l LEFT JOIN copy c ON c.location_id = l.id GROUP BY l.kind",
    )?;
    let map = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<HashMap<String, i64>, _>>()?;
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import::{parse_deck, Board};

    #[test]
    fn add_to_box_new_and_existing() {
        let mut conn = sample_db();
        let p1 = "00000000-0000-0000-0000-000000000001".to_string();
        let p3 = "00000000-0000-0000-0000-000000000003".to_string();
        assert!(add_to_box(&mut conn, None, None, &[(p1.clone(), 1, false)]).is_err(), "a box is needed");
        let (b, n) = add_to_box(&mut conn, None, Some(" Binder "), &[(p1.clone(), 2, false), (p3.clone(), 1, true)]).unwrap();
        assert_eq!(n, 3);
        // Same printing and finish: one row, counted up; the foil stays its own row.
        add_to_box(&mut conn, Some(b), None, &[(p1.clone(), 1, false), (p1.clone(), 1, true)]).unwrap();
        let rows: Vec<(String, i64, String)> = conn
            .prepare("SELECT scryfall_id, qty, finish FROM copy WHERE location_id = ?1 ORDER BY scryfall_id, finish")
            .unwrap()
            .query_map([b], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<std::result::Result<_, _>>()
            .unwrap();
        assert_eq!(rows, vec![(p1.clone(), 1, "foil".into()), (p1.clone(), 3, "normal".into()), (p3, 1, "foil".into())]);
        assert_eq!(location_id(&conn, "box", "Binder").unwrap(), Some(b), "the new box got its name trimmed");
        assert!(add_to_box(&mut conn, None, None, &[("nope".into(), 1, false)]).is_err());
    }

    /// A database with a few made-up cards: Sol Ring, Sheoldred, Swamp.
    fn sample_db() -> Connection {
        let conn = db::open_in_memory().unwrap();
        for (oracle, name, type_line, printing, set, num) in [
            ("o-sol", "Sol Ring", "Artifact", "00000000-0000-0000-0000-000000000001", "CMM", "464"),
            ("o-sol", "Sol Ring", "Artifact", "00000000-0000-0000-0000-000000000002", "C21", "263"),
            ("o-sheo", "Sheoldred, Whispering One", "Legendary Creature — Phyrexian Praetor", "00000000-0000-0000-0000-000000000003", "NPH", "73"),
            ("o-swamp", "Swamp", "Basic Land — Swamp", "00000000-0000-0000-0000-000000000004", "FDN", "280"),
        ] {
            conn.execute(
                "INSERT OR IGNORE INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity,
                    produced_mana, keywords, game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 0, ?3, '', '', '', '[]', 0, '[]', '[]', 0)",
                params![oracle, name, type_line],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
                 VALUES (?1, ?2, ?3, ?3, ?4, 'rare', 'en', '{}', 0)",
                params![printing, oracle, set, num],
            )
            .unwrap();
        }
        conn
    }

    #[test]
    fn tokens_are_recognised() {
        let conn = sample_db();
        conn.execute(
            "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity,
                produced_mana, keywords, game_changer, faces, tokens, updated_at)
             VALUES ('o-zombie', 'Zombie', 'token', 0, 'Token Creature — Zombie', 'B', 'B', '', '[]', 0, '[]', '[]', 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
             VALUES ('00000000-0000-0000-0000-0000000000aa', 'o-zombie', 'TDMU', 'TDMU', '7', 'common', 'en', '{}', 0)",
            [],
        )
        .unwrap();
        assert!(is_token_printing(&conn, "00000000-0000-0000-0000-0000000000aa").unwrap());
        assert!(!is_token_printing(&conn, "00000000-0000-0000-0000-000000000001").unwrap());
        assert!(!is_token_printing(&conn, "not-stored").unwrap());
    }

    fn deck(conn: &mut Connection, name: &str, text: &str) -> i64 {
        let parsed = parse_deck(text);
        let lines: Vec<(DeckLine, String)> = parsed
            .lines
            .into_iter()
            .map(|l| {
                let id = match (&l.set, &l.collector_number) {
                    (Some(s), Some(n)) => printing_by_set_number(conn, s, n).unwrap(),
                    _ => printing_by_name(conn, &l.name).unwrap(),
                }
                .unwrap();
                (l, id)
            })
            .collect();
        replace_deck(conn, name, &lines).unwrap()
    }

    #[test]
    fn finding_printings() {
        let conn = sample_db();
        assert_eq!(
            printing_by_set_number(&conn, "c21", "263").unwrap().as_deref(),
            Some("00000000-0000-0000-0000-000000000002")
        );
        assert_eq!(
            printing_by_name(&conn, "sol ring").unwrap().as_deref(),
            Some("00000000-0000-0000-0000-000000000001")
        );
        assert_eq!(printing_by_name(&conn, "Nope").unwrap(), None);
    }

    #[test]
    fn box_import_and_diff() {
        let mut conn = sample_db();
        let row = |id: &str, qty| CsvRow {
            line: 0,
            name: String::new(),
            scryfall_id: id.into(),
            qty,
            finish: "normal".into(),
            condition: None,
            lang: Some("en".into()),
            is_proxy: false,
            purchase_price: None,
            added_at: None,
        };
        let first = vec![row("00000000-0000-0000-0000-000000000001", 2), row("unknown", 1)];
        let d = diff_box(&conn, "Red", &first).unwrap();
        assert_eq!(d.added.len(), 2);
        let (id, skipped) = replace_box(&mut conn, "Red", &first).unwrap();
        assert_eq!(skipped, 1);

        let second = vec![row("00000000-0000-0000-0000-000000000001", 3), row("00000000-0000-0000-0000-000000000003", 1)];
        let d = diff_box(&conn, "Red", &second).unwrap();
        assert_eq!((d.added.len(), d.changed.len(), d.removed.len()), (1, 1, 0));
        assert_eq!(d.changed[0].name, "Sol Ring");
        assert_eq!((d.changed[0].before, d.changed[0].after), (2, 3));
        let (id2, _) = replace_box(&mut conn, "Red", &second).unwrap();
        assert_eq!(id, id2, "same box reused");
        let locs = list_locations(&conn).unwrap();
        assert_eq!((locs[0].cards, locs[0].entries), (4, 2));
    }

    #[test]
    fn decks_and_shared_cards() {
        let mut conn = sample_db();
        let a = deck(&mut conn, "Ratadrabik", "// COMMANDER\n1 Sheoldred, Whispering One\n\n1 Sol Ring (CMM) 464\n12 Swamp\n");
        let b = deck(&mut conn, "Other", "1 Sheoldred, Whispering One\n1 Sol Ring (C21) 263\n10 Swamp\n");
        deck(&mut conn, "Third", "1 Sheoldred, Whispering One\n");

        let locs = list_locations(&conn).unwrap();
        let rata = locs.iter().find(|l| l.name == "Ratadrabik").unwrap();
        assert_eq!(rata.cards, 14);
        assert_eq!(rata.commanders, vec!["Sheoldred, Whispering One".to_string()]);

        // Sheoldred (3 decks) and Sol Ring (2 decks) are shared; Swamp is a basic land, so not listed.
        let shared = shared_cards(&conn).unwrap();
        let names: Vec<_> = shared.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Sheoldred, Whispering One", "Sol Ring"]);
        assert_eq!(shared[0].decks.len(), 3);

        // One real Sheoldred, in Ratadrabik; a proxy in Other; nothing in Third.
        let third = location_id(&conn, "deck", "Third").unwrap().unwrap();
        resolve_shared(
            &mut conn,
            "o-sheo",
            &[
                DeckDecision { deck_id: a, holding: Holding::Real },
                DeckDecision { deck_id: b, holding: Holding::Proxy },
                DeckDecision { deck_id: third, holding: Holding::Absent },
            ],
        )
        .unwrap();
        assert_eq!(shared_count(&conn).unwrap(), 1, "only Sol Ring left");
        let locs = list_locations(&conn).unwrap();
        assert_eq!(locs.iter().find(|l| l.name == "Other").unwrap().proxies, 1);
        assert_eq!(locs.iter().find(|l| l.name == "Third").unwrap().cards, 0);
        // The slot stays: "Third" still asks for Sheoldred.
        let slots: i64 = conn.query_row("SELECT COUNT(*) FROM deck_slot WHERE deck_id = ?1", [third], |r| r.get(0)).unwrap();
        assert_eq!(slots, 1);

        // Re-importing a deck that holds Sheoldred makes it come back for review.
        deck(&mut conn, "Third", "1 Sheoldred, Whispering One\n");
        assert_eq!(shared_count(&conn).unwrap(), 2);
        let _ = Board::Main;
    }
}
