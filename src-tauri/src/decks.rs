//! The Decks tab: commander tiles, a deck's cards with where each one physically is,
//! and moving copies between decks and boxes.
//!
//! A slot (what the decklist asks for) gets its status live from the copies (what exists where):
//! Here, Proxy (here, but some are proxies), In a box, In another deck, or Missing.
//! Moves always act on one physical copy at a time.

use crate::i18n::tr;
use crate::error::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

// ---------- Where copies are ----------

/// Copies of one card in one location.
#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub location_id: i64,
    pub name: String,
    pub kind: String,
    /// Real copies there (proxies are never offered as a source).
    pub qty: i64,
}

#[derive(Debug, Clone, Default)]
struct Held {
    real: i64,
    proxies: i64,
}

/// For every card: what each location holds of it.
struct Copies {
    by_card: HashMap<String, Vec<(Source, Held)>>,
}

impl Copies {
    fn load(conn: &Connection) -> Result<Self> {
        let mut st = conn.prepare(
            "SELECT p.oracle_id, l.id, l.name, l.kind,
                    SUM(CASE WHEN cp.is_proxy THEN 0 ELSE cp.qty END),
                    SUM(CASE WHEN cp.is_proxy THEN cp.qty ELSE 0 END)
             FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
             GROUP BY p.oracle_id, l.id
             ORDER BY l.kind, l.name COLLATE NOCASE",
        )?;
        let mut by_card: HashMap<String, Vec<(Source, Held)>> = HashMap::new();
        for row in st.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                Source { location_id: r.get(1)?, name: r.get(2)?, kind: r.get(3)?, qty: r.get(4)? },
                Held { real: r.get(4)?, proxies: r.get(5)? },
            ))
        })? {
            let (oracle, src, held) = row?;
            by_card.entry(oracle).or_default().push((src, held));
        }
        Ok(Self { by_card })
    }

    fn here(&self, oracle: &str, deck: i64) -> Held {
        self.by_card
            .get(oracle)
            .and_then(|v| v.iter().find(|(s, _)| s.location_id == deck))
            .map(|(_, h)| h.clone())
            .unwrap_or_default()
    }

    /// Real copies outside this deck: boxes first, then decks (the order of the query).
    fn elsewhere(&self, oracle: &str, deck: i64) -> Vec<Source> {
        self.by_card
            .get(oracle)
            .map(|v| {
                v.iter()
                    .filter(|(s, _)| s.location_id != deck && s.qty > 0)
                    .map(|(s, _)| s.clone())
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Every copy the list asks for is here, all real.
    Here,
    /// Every copy is here, some of them proxies.
    Proxy,
    /// Short here, and a real copy sits in a storage box.
    InBox,
    /// Short here, and the real copies are in other decks.
    OtherDeck,
    /// Short here, and no real copy exists anywhere.
    Missing,
}

fn status(wanted: i64, here: &Held, elsewhere: &[Source]) -> Status {
    if here.real >= wanted {
        Status::Here
    } else if here.real + here.proxies >= wanted {
        Status::Proxy
    } else if elsewhere.iter().any(|s| s.kind == "box") {
        Status::InBox
    } else if !elsewhere.is_empty() {
        Status::OtherDeck
    } else {
        Status::Missing
    }
}

// ---------- Deck tiles ----------

#[derive(Debug, Clone, Serialize)]
pub struct Commander {
    pub oracle_id: String,
    pub name: String,
    /// Printing whose art is shown: a copy in the deck, else the decklist's printing.
    pub scryfall_id: String,
    pub artist: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckTile {
    pub id: i64,
    pub name: String,
    pub commanders: Vec<Commander>,
    /// Colour identity in WUBRG order: the commanders', or every card's when there is no commander.
    pub color_identity: String,
    /// Cards in the commander and main boards.
    pub cards: i64,
    /// Cards (counting quantities) the list asks for that are not physically here, by reason.
    pub in_box: i64,
    pub other_deck: i64,
    pub missing: i64,
    /// Proxies standing in for cards of the list.
    pub proxies: i64,
    /// Commander rules the deck fails (see stats.rs).
    pub failed_rules: Vec<String>,
    /// Accent hue chosen by hand (0-359); None = from the commander's art.
    pub accent: Option<i64>,
    /// The hexagon's number: the bracket aimed for, or a higher one when its cards need it.
    pub bracket: i64,
    /// Planned deck: a list only, no physical card in it yet.
    pub planned: bool,
}

struct SlotRow {
    id: i64,
    deck_id: i64,
    oracle_id: String,
    qty: i64,
    board: String,
    preferred: Option<String>,
    color_identity: String,
}

fn slot_rows(conn: &Connection, deck: Option<i64>) -> Result<Vec<SlotRow>> {
    let mut st = conn.prepare(
        "SELECT s.id, s.deck_id, s.oracle_id, s.qty, s.board, s.preferred_printing, c.color_identity
         FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         WHERE ?1 IS NULL OR s.deck_id = ?1",
    )?;
    let rows = st
        .query_map([deck], |r| {
            Ok(SlotRow {
                id: r.get(0)?,
                deck_id: r.get(1)?,
                oracle_id: r.get(2)?,
                qty: r.get(3)?,
                board: r.get(4)?,
                preferred: r.get(5)?,
                color_identity: r.get(6)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Colours in WUBRG order, without repeats.
fn wubrg(colors: impl Iterator<Item = char>) -> String {
    let set: Vec<char> = colors.collect();
    "WUBRG".chars().filter(|c| set.contains(c)).collect()
}

/// The printing to show for a card in a deck: the one chosen for the list, else a copy that is there,
/// else any printing of the card.
fn shown_printing(conn: &Connection, deck: i64, oracle: &str, preferred: Option<&str>) -> Result<String> {
    let here: Option<String> = conn
        .query_row(
            "SELECT cp.scryfall_id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2 ORDER BY cp.is_proxy, cp.id LIMIT 1",
            params![deck, oracle],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = preferred.map(String::from).or(here) {
        return Ok(id);
    }
    Ok(conn.query_row(
        "SELECT scryfall_id FROM printing WHERE oracle_id = ?1 ORDER BY lang = 'en' DESC, rowid LIMIT 1",
        [oracle],
        |r| r.get(0),
    )?)
}

fn commanders(conn: &Connection, deck: i64, slots: &[&SlotRow]) -> Result<Vec<Commander>> {
    let mut out = Vec::new();
    for s in slots.iter().filter(|s| s.board == "commander") {
        let sid = shown_printing(conn, deck, &s.oracle_id, s.preferred.as_deref())?;
        let (name, artist) = conn.query_row(
            "SELECT c.name, p.artist FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [&sid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        out.push(Commander { oracle_id: s.oracle_id.clone(), name, scryfall_id: sid, artist });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// One tile per deck, sorted by name.
pub fn deck_tiles(conn: &Connection) -> Result<Vec<DeckTile>> {
    let copies = Copies::load(conn)?;
    let slots = slot_rows(conn, None)?;
    let mut per_deck: BTreeMap<i64, Vec<&SlotRow>> = BTreeMap::new();
    for s in &slots {
        per_deck.entry(s.deck_id).or_default().push(s);
    }
    let mut st = conn.prepare("SELECT id, name FROM location WHERE kind = 'deck' ORDER BY name COLLATE NOCASE")?;
    let decks = st
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let tags = crate::tags::Tags::load(conn)?;
    let mut out = Vec::new();
    for (id, name) in decks {
        let slots = per_deck.remove(&id).unwrap_or_default();
        let cmds: Vec<&SlotRow> = slots.iter().copied().filter(|s| s.board == "commander").collect();
        let identity_from = if cmds.is_empty() { &slots } else { &cmds };
        let mut tile = DeckTile {
            id,
            name,
            commanders: commanders(conn, id, &slots)?,
            color_identity: wubrg(identity_from.iter().flat_map(|s| s.color_identity.chars())),
            cards: 0,
            in_box: 0,
            other_deck: 0,
            missing: 0,
            proxies: 0,
            failed_rules: crate::stats::failed_rules(conn, id, &tags)?,
            accent: accent(conn, id)?,
            bracket: crate::stats::shown_bracket(conn, id, &tags)?,
            planned: !conn.query_row("SELECT EXISTS (SELECT 1 FROM copy WHERE location_id = ?1)", [id], |r| r.get::<_, bool>(0))?,
        };
        for s in slots.iter().filter(|s| s.board != "maybe") {
            tile.cards += s.qty;
            let here = copies.here(&s.oracle_id, id);
            let short = s.qty - here.real - here.proxies;
            tile.proxies += here.proxies.min((s.qty - here.real).max(0));
            match status(s.qty, &here, &copies.elsewhere(&s.oracle_id, id)) {
                Status::InBox => tile.in_box += short,
                Status::OtherDeck => tile.other_deck += short,
                Status::Missing => tile.missing += short,
                Status::Here | Status::Proxy => {}
            }
        }
        out.push(tile);
    }
    Ok(out)
}

// ---------- One deck ----------

#[derive(Debug, Clone, Serialize)]
pub struct SlotView {
    pub slot_id: i64,
    pub oracle_id: String,
    pub name: String,
    pub mana_cost: Option<String>,
    pub cmc: f64,
    pub type_line: String,
    pub colors: String,
    /// commander, main or maybe.
    pub board: String,
    /// Copies the list asks for.
    pub qty: i64,
    /// Printing shown as the thumbnail, and its set, number and artist.
    pub scryfall_id: String,
    pub set_code: String,
    pub collector_number: String,
    pub artist: Option<String>,
    /// Real copies here, and proxies here.
    pub here: i64,
    pub proxies: i64,
    pub status: Status,
    /// Real copies in other locations, boxes first.
    pub elsewhere: Vec<Source>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckView {
    pub id: i64,
    pub name: String,
    pub commanders: Vec<Commander>,
    pub color_identity: String,
    pub slots: Vec<SlotView>,
    /// Accent hue chosen by hand; None = from the commander's art.
    pub accent: Option<i64>,
    /// The hexagon's number: the bracket aimed for, or a higher one when its cards need it.
    pub bracket: i64,
    /// The bracket aimed for (Info), if one is.
    pub target: Option<i64>,
    /// The kind of deck aimed for (an EDHREC theme slug of its commander), if chosen.
    pub theme: Option<String>,
}

fn accent(conn: &Connection, deck: i64) -> Result<Option<i64>> {
    Ok(conn.query_row("SELECT accent FROM deck WHERE location_id = ?1", [deck], |r| r.get(0)).optional()?.flatten())
}

/// Sets the deck's accent hue (None: back to the colours of its commander's art).
pub fn set_accent(conn: &Connection, deck: i64, hue: Option<i64>) -> Result<()> {
    if hue.is_some_and(|h| !(0..360).contains(&h)) {
        return Err(Error::Other(tr("a hue is between 0 and 359").into()));
    }
    conn.execute("UPDATE deck SET accent = ?1 WHERE location_id = ?2 AND accent IS NOT ?1", params![hue, deck])?;
    Ok(())
}

/// Moves a card of the list to another board: "main", "maybe" or "commander". As commander it replaces the
/// commander(s) (they go to the main deck) unless `partner` is set, which adds it as the second one.
pub fn set_slot_board(conn: &Connection, deck: i64, slot: i64, board: &str, partner: bool) -> Result<()> {
    if !matches!(board, "main" | "maybe" | "commander") {
        return Err(Error::Other(format!("unknown board {board}")));
    }
    let current: String = conn
        .query_row("SELECT board FROM deck_slot WHERE id = ?1 AND deck_id = ?2", params![slot, deck], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::Other(tr("this card is no longer in the deck").into()))?;
    if current == board {
        return Ok(());
    }
    if board == "commander" {
        let others: i64 = conn.query_row(
            "SELECT COUNT(*) FROM deck_slot WHERE deck_id = ?1 AND board = 'commander' AND id <> ?2",
            params![deck, slot],
            |r| r.get(0),
        )?;
        if partner && others >= 2 {
            return Err(Error::Other(tr("this deck already has two commanders").into()));
        }
        if !partner {
            conn.execute("UPDATE deck_slot SET board = 'main' WHERE deck_id = ?1 AND board = 'commander' AND id <> ?2", params![deck, slot])?;
        }
        // A commander is a single card.
        conn.execute("UPDATE deck_slot SET board = 'commander', qty = 1 WHERE id = ?1", [slot])?;
    } else {
        conn.execute("UPDATE deck_slot SET board = ?1 WHERE id = ?2", params![board, slot])?;
    }
    Ok(())
}

/// The printing a deck shows for a card (its art, and the one used for a proxy); None = automatic.
pub fn set_slot_printing(conn: &Connection, deck: i64, slot: i64, scryfall_id: Option<&str>) -> Result<()> {
    if let Some(id) = scryfall_id {
        let same_card: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM printing p JOIN deck_slot s ON s.oracle_id = p.oracle_id
             WHERE p.scryfall_id = ?1 AND s.id = ?2 AND s.deck_id = ?3)",
            params![id, slot, deck],
            |r| r.get(0),
        )?;
        if !same_card {
            return Err(Error::Other(tr("that printing is not of this card").into()));
        }
    }
    conn.execute(
        "UPDATE deck_slot SET preferred_printing = ?1 WHERE id = ?2 AND deck_id = ?3 AND preferred_printing IS NOT ?1",
        params![scryfall_id, slot, deck],
    )?;
    Ok(())
}

pub fn deck_view(conn: &Connection, deck: i64) -> Result<DeckView> {
    let name: String = conn
        .query_row("SELECT name FROM location WHERE id = ?1 AND kind = 'deck'", [deck], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::Other(tr("this deck no longer exists").into()))?;
    let copies = Copies::load(conn)?;
    let rows = slot_rows(conn, Some(deck))?;
    let refs: Vec<&SlotRow> = rows.iter().collect();
    let cmds: Vec<&SlotRow> = rows.iter().filter(|s| s.board == "commander").collect();
    let identity_from = if cmds.is_empty() { &refs } else { &cmds };
    let color_identity = wubrg(identity_from.iter().flat_map(|s| s.color_identity.chars()));

    let mut card = conn.prepare("SELECT name, mana_cost, cmc, type_line, colors FROM card WHERE oracle_id = ?1")?;
    let mut slots = Vec::new();
    for s in &rows {
        let (name, mana_cost, cmc, type_line, colors) =
            card.query_row([&s.oracle_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?;
        let here = copies.here(&s.oracle_id, deck);
        let elsewhere = copies.elsewhere(&s.oracle_id, deck);
        let shown = shown_printing(conn, deck, &s.oracle_id, s.preferred.as_deref())?;
        let (set_code, collector_number, artist) = conn.query_row(
            "SELECT set_code, collector_number, artist FROM printing WHERE scryfall_id = ?1",
            [&shown],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)),
        )?;
        slots.push(SlotView {
            slot_id: s.id,
            oracle_id: s.oracle_id.clone(),
            name,
            mana_cost,
            cmc,
            type_line,
            colors,
            board: s.board.clone(),
            qty: s.qty,
            scryfall_id: shown,
            set_code: set_code.to_uppercase(),
            collector_number,
            artist,
            here: here.real,
            proxies: here.proxies,
            status: status(s.qty, &here, &elsewhere),
            elsewhere,
        });
    }
    slots.sort_by(|a, b| a.name.cmp(&b.name));
    let bracket = crate::stats::shown_bracket(conn, deck, &crate::tags::Tags::load(conn)?)?;
    let target = crate::stats::deck_aim(conn, deck)?.bracket.map(i64::from);
    Ok(DeckView { target, id: deck, name, commanders: commanders(conn, deck, &refs)?, color_identity, slots, accent: accent(conn, deck)?, bracket, theme: crate::stats::deck_aim(conn, deck)?.theme })
}

// ---------- Moving copies ----------

/// The fields that make two copy rows interchangeable.
struct CopyRow {
    id: i64,
    scryfall_id: String,
    location_id: i64,
    qty: i64,
    finish: String,
    condition: Option<String>,
    lang: Option<String>,
    is_proxy: bool,
    purchase_price: Option<f64>,
    added_at: Option<String>,
}

fn copy_row(tx: &Transaction, id: i64) -> Result<CopyRow> {
    tx.query_row(
        "SELECT id, scryfall_id, location_id, qty, finish, condition, lang, is_proxy, purchase_price, added_at
         FROM copy WHERE id = ?1",
        [id],
        |r| {
            Ok(CopyRow {
                id: r.get(0)?,
                scryfall_id: r.get(1)?,
                location_id: r.get(2)?,
                qty: r.get(3)?,
                finish: r.get(4)?,
                condition: r.get(5)?,
                lang: r.get(6)?,
                is_proxy: r.get(7)?,
                purchase_price: r.get(8)?,
                added_at: r.get(9)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Error::Other(tr("this copy no longer exists").into()))
}

/// Takes one copy off a row (deleting the row when it was the last).
fn take_one(tx: &Transaction, c: &CopyRow) -> Result<()> {
    if c.qty > 1 {
        tx.execute("UPDATE copy SET qty = qty - 1 WHERE id = ?1", [c.id])?;
    } else {
        tx.execute("DELETE FROM copy WHERE id = ?1", [c.id])?;
    }
    Ok(())
}

/// Puts one copy like `c` (but at `location`, proxy or not) into a matching row, or a new one.
fn put_one(tx: &Transaction, c: &CopyRow, location: i64, is_proxy: bool) -> Result<()> {
    put_n(tx, c, location, is_proxy, 1)
}

/// Puts `n` copies like `c` at `location`, merging with a matching row when there is one.
fn put_n(tx: &Transaction, c: &CopyRow, location: i64, is_proxy: bool, n: i64) -> Result<()> {
    let existing: Option<i64> = tx
        .query_row(
            "SELECT id FROM copy WHERE location_id = ?1 AND scryfall_id = ?2 AND finish = ?3
               AND condition IS ?4 AND lang IS ?5 AND is_proxy = ?6 LIMIT 1",
            params![location, c.scryfall_id, c.finish, c.condition, c.lang, is_proxy],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => tx.execute("UPDATE copy SET qty = qty + ?1 WHERE id = ?2", params![n, id])?,
        None => tx.execute(
            "INSERT INTO copy (scryfall_id, location_id, qty, finish, condition, lang, is_proxy, purchase_price, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![c.scryfall_id, location, n, c.finish, c.condition, c.lang, is_proxy, c.purchase_price, c.added_at],
        )?,
    };
    Ok(())
}

fn oracle_of(tx: &Transaction, scryfall_id: &str) -> Result<String> {
    Ok(tx.query_row("SELECT oracle_id FROM printing WHERE scryfall_id = ?1", [scryfall_id], |r| r.get(0))?)
}

/// When a real copy arrives in a deck that already had enough cards for its list thanks to proxies,
/// the proxies it replaces are taken out. Returns how many were removed.
fn drop_surplus_proxies(tx: &Transaction, deck: i64, oracle: &str) -> Result<i64> {
    let wanted: i64 = tx.query_row(
        "SELECT COALESCE(SUM(qty), 0) FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2",
        params![deck, oracle],
        |r| r.get(0),
    )?;
    let (real, proxies): (i64, i64) = tx.query_row(
        "SELECT COALESCE(SUM(CASE WHEN cp.is_proxy THEN 0 ELSE cp.qty END), 0),
                COALESCE(SUM(CASE WHEN cp.is_proxy THEN cp.qty ELSE 0 END), 0)
         FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
         WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
        params![deck, oracle],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // A deck with no slot for the card keeps its proxies: they may be there on purpose.
    let surplus = if wanted == 0 { 0 } else { (real + proxies - wanted).min(proxies).max(0) };
    for _ in 0..surplus {
        let id: i64 = tx.query_row(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2 AND cp.is_proxy LIMIT 1",
            params![deck, oracle],
            |r| r.get(0),
        )?;
        let row = copy_row(tx, id)?;
        take_one(tx, &row)?;
    }
    Ok(surplus)
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveResult {
    /// Proxies taken out of the destination deck because the real card replaced them.
    pub proxies_removed: i64,
    /// The destination deck's list did not ask for this many copies, so it now does.
    pub added_to_list: bool,
}

/// A deck shows the cards its list asks for. When a deck holds more copies of a card than its list
/// asks for (a card moved in by hand), the list grows to match: a new main-board slot, or a larger one.
fn grow_list(tx: &Transaction, deck: i64, oracle: &str, printing: &str) -> Result<bool> {
    let wanted: i64 = tx.query_row(
        "SELECT COALESCE(SUM(qty), 0) FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2",
        params![deck, oracle],
        |r| r.get(0),
    )?;
    let held: i64 = tx.query_row(
        "SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
         WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
        params![deck, oracle],
        |r| r.get(0),
    )?;
    if held <= wanted {
        return Ok(false);
    }
    tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
    let slot: Option<i64> = tx
        .query_row(
            "SELECT id FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2
             ORDER BY board = 'main' DESC, board = 'commander' DESC LIMIT 1",
            params![deck, oracle],
            |r| r.get(0),
        )
        .optional()?;
    match slot {
        Some(id) => tx.execute("UPDATE deck_slot SET qty = qty + ?1 WHERE id = ?2", params![held - wanted, id])?,
        None => tx.execute(
            "INSERT INTO deck_slot (deck_id, oracle_id, qty, board, preferred_printing) VALUES (?1, ?2, ?3, 'main', ?4)",
            params![deck, oracle, held - wanted, printing],
        )?,
    };
    Ok(true)
}

fn location_kind(tx: &Connection, id: i64) -> Result<String> {
    tx.query_row("SELECT kind FROM location WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| Error::Other(tr("this deck or box no longer exists").into()))
}

fn move_in(tx: &Transaction, c: &CopyRow, to: i64) -> Result<MoveResult> {
    if c.location_id == to {
        return Err(Error::Other(tr("the copy is already there").into()));
    }
    let kind = location_kind(tx, to)?;
    take_one(tx, c)?;
    put_one(tx, c, to, c.is_proxy)?;
    if kind != "deck" {
        return Ok(MoveResult { proxies_removed: 0, added_to_list: false });
    }
    let oracle = oracle_of(tx, &c.scryfall_id)?;
    // First the proxies the real card replaces, then the list, so a replaced proxy does not grow it.
    let proxies_removed = if c.is_proxy { 0 } else { drop_surplus_proxies(tx, to, &oracle)? };
    let added_to_list = grow_list(tx, to, &oracle, &c.scryfall_id)?;
    Ok(MoveResult { proxies_removed, added_to_list })
}

/// Moves one copy from a copy row to another deck or box.
pub fn move_copy(conn: &mut Connection, copy_id: i64, to: i64) -> Result<MoveResult> {
    let tx = conn.transaction()?;
    let c = copy_row(&tx, copy_id)?;
    let r = move_in(&tx, &c, to)?;
    tx.commit()?;
    Ok(r)
}

/// "Move here" / "Pull from box": brings one real copy of a card from a location into a deck.
/// The decklist's printing is taken first when that location has it.
pub fn bring_here(conn: &mut Connection, deck: i64, oracle_id: &str, from: i64) -> Result<MoveResult> {
    let tx = conn.transaction()?;
    let id: i64 = tx
        .query_row(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2 AND NOT cp.is_proxy
             ORDER BY cp.scryfall_id = (SELECT preferred_printing FROM deck_slot
                                        WHERE deck_id = ?3 AND oracle_id = ?2 LIMIT 1) DESC,
                      cp.finish = 'normal' DESC, cp.id
             LIMIT 1",
            params![from, oracle_id, deck],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::Other(tr("no real copy of this card is there any more").into()))?;
    let c = copy_row(&tx, id)?;
    let r = move_in(&tx, &c, deck)?;
    tx.commit()?;
    Ok(r)
}

/// "Mark as proxy": records one proxy of the card in the deck, in the decklist's printing.
pub fn add_proxy(conn: &mut Connection, deck: i64, oracle_id: &str) -> Result<()> {
    let tx = conn.transaction()?;
    let preferred: Option<String> = tx
        .query_row(
            "SELECT preferred_printing FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 LIMIT 1",
            params![deck, oracle_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let sid = shown_printing(&tx, deck, oracle_id, preferred.as_deref())?;
    let template = CopyRow {
        id: 0,
        scryfall_id: sid,
        location_id: deck,
        qty: 1,
        finish: "normal".into(),
        condition: None,
        lang: None,
        is_proxy: true,
        purchase_price: None,
        added_at: None,
    };
    put_one(&tx, &template, deck, true)?;
    tx.commit()?;
    Ok(())
}

/// Turns one copy of a row into a proxy, or back into a real card.
pub fn set_proxy(conn: &mut Connection, copy_id: i64, is_proxy: bool) -> Result<()> {
    let tx = conn.transaction()?;
    let c = copy_row(&tx, copy_id)?;
    if c.is_proxy != is_proxy {
        take_one(&tx, &c)?;
        put_one(&tx, &c, c.location_id, is_proxy)?;
    }
    tx.commit()?;
    Ok(())
}

/// The deck's card sheet: turns one copy of the card already in the deck into a proxy (or a proxy
/// back into a real card). Errors when the deck holds no such copy.
pub fn set_proxy_in_deck(conn: &mut Connection, deck: i64, oracle_id: &str, is_proxy: bool) -> Result<()> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2 AND cp.is_proxy = ?3 ORDER BY cp.id LIMIT 1",
            params![deck, oracle_id, !is_proxy],
            |r| r.get(0),
        )
        .optional()?;
    match id {
        Some(id) => set_proxy(conn, id, is_proxy),
        None => Err(Error::Other(
            if is_proxy {
                tr("no real copy of this card in the deck")
            } else {
                tr("no proxy of this card in the deck")
            }
            .into(),
        )),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoveResult {
    /// Real copies moved out to the box.
    pub moved: i64,
    /// Proxies and basic lands that were in the deck and are no longer recorded.
    pub discarded: i64,
}

/// "Remove from deck": the deck's list stops asking for the card (every board).
/// Real copies still in the deck go to `to_box`, so no copy is left in a deck that does not list it;
/// proxies and basic lands there are dropped (neither is tracked in the collection).
/// When a real copy is there and no box is given, nothing changes and an error says so.
pub fn remove_from_deck(conn: &mut Connection, deck: i64, oracle_id: &str, to_box: Option<i64>) -> Result<RemoveResult> {
    let tx = conn.transaction()?;
    let basic: bool = tx
        .query_row("SELECT type_line LIKE 'Basic %' FROM card WHERE oracle_id = ?1", [oracle_id], |r| r.get(0))
        .optional()?
        .unwrap_or(false);
    let ids: Vec<i64> = tx
        .prepare(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
        )?
        .query_map(params![deck, oracle_id], |r| r.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut result = RemoveResult { moved: 0, discarded: 0 };
    for id in ids {
        let c = copy_row(&tx, id)?;
        tx.execute("DELETE FROM copy WHERE id = ?1", [id])?;
        if c.is_proxy || basic {
            result.discarded += c.qty;
            continue;
        }
        let to = to_box.ok_or_else(|| Error::Other(tr("a real copy is still in the deck: choose the box it goes to").into()))?;
        if location_kind(&tx, to)? != "box" {
            return Err(Error::Other(tr("copies taken out of a deck go to a box").into()));
        }
        put_n(&tx, &c, to, false, c.qty)?;
        result.moved += c.qty;
    }
    tx.execute("DELETE FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2", params![deck, oracle_id])?;
    tx.commit()?;
    Ok(result)
}

/// Every box and deck, for the "Move one to…" menu.
#[derive(Debug, Clone, Serialize)]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub kind: String,
}

pub fn places(conn: &Connection) -> Result<Vec<Place>> {
    let mut st = conn.prepare("SELECT id, name, kind FROM location ORDER BY kind, name COLLATE NOCASE")?;
    let list = st
        .query_map([], |r| Ok(Place { id: r.get(0)?, name: r.get(1)?, kind: r.get(2)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(list)
}

// ---------- Whole-deck actions ----------

#[derive(Debug, Default, Serialize)]
pub struct PullResult {
    /// Real copies brought from boxes.
    pub moved: i64,
    /// Proxies taken out because a real copy replaced them.
    pub proxies_removed: i64,
}

/// "Gather from boxes" (the checklist): the cards ticked in one or more boxes come into the deck.
/// Items: (card, box, copies). Never more than the deck still needs; a card no longer in that box
/// is skipped.
pub fn gather(conn: &mut Connection, deck: i64, items: &[(String, i64, i64)]) -> Result<PullResult> {
    let mut out = PullResult::default();
    for (oracle, from, n) in items {
        for _ in 0..*n {
            let view = deck_view(conn, deck)?;
            let Some(s) = view.slots.iter().find(|s| &s.oracle_id == oracle && s.board != "maybe") else { break };
            let wanted: i64 = view.slots.iter().filter(|x| &x.oracle_id == oracle && x.board != "maybe").map(|x| x.qty).sum();
            if s.here >= wanted || !s.elsewhere.iter().any(|e| e.location_id == *from && e.qty > 0) {
                break;
            }
            let r = bring_here(conn, deck, oracle, *from)?;
            out.moved += 1;
            out.proxies_removed += r.proxies_removed;
        }
    }
    Ok(out)
}

/// "Pull everything from boxes": for every card the deck is short of (counting proxies as short,
/// since a real copy replaces them), brings real copies from storage boxes. Other decks are left alone.
pub fn pull_from_boxes(conn: &mut Connection, deck: i64) -> Result<PullResult> {
    let view = deck_view(conn, deck)?;
    let mut out = PullResult::default();
    for s in view.slots.iter().filter(|s| s.board != "maybe") {
        let mut short = s.qty - s.here;
        for src in s.elsewhere.iter().filter(|src| src.kind == "box") {
            let mut left = src.qty;
            while short > 0 && left > 0 {
                let r = bring_here(conn, deck, &s.oracle_id, src.location_id)?;
                out.moved += 1;
                out.proxies_removed += r.proxies_removed;
                short -= 1;
                left -= 1;
            }
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct OwnedResult {
    /// New real copies recorded in the deck.
    pub added: i64,
    /// Proxies in the deck turned into real cards.
    pub made_real: i64,
    /// Cards left as they were because a real copy is in a box or another deck ("Pull it from box"
    /// moves those), or because they are basic lands (not tracked).
    pub skipped: Vec<String>,
}

/// "Mark as owned" (several cards at once): the chosen cards of a deck become real copies in it.
/// Proxies there turn real first, then new copies of the printing the deck shows are recorded for
/// the rest. Cards with a real copy somewhere else are left alone, so nothing is counted twice,
/// unless `even_elsewhere` (Warren said "Here, in the deck" for them: that copy is another one).
pub fn mark_owned(conn: &mut Connection, deck: i64, oracle_ids: &[String], even_elsewhere: bool) -> Result<OwnedResult> {
    let view = deck_view(conn, deck)?;
    let tx = conn.transaction()?;
    let mut out = OwnedResult::default();
    for s in view.slots.iter().filter(|s| oracle_ids.contains(&s.oracle_id)) {
        let mut short = s.qty - s.here;
        if short <= 0 {
            continue;
        }
        if s.type_line.starts_with("Basic ") || (!even_elsewhere && !s.elsewhere.is_empty()) {
            out.skipped.push(s.name.clone());
            continue;
        }
        let proxies: Vec<i64> = tx
            .prepare(
                "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE cp.location_id = ?1 AND p.oracle_id = ?2 AND cp.is_proxy",
            )?
            .query_map(params![deck, s.oracle_id], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for id in proxies {
            let mut c = copy_row(&tx, id)?;
            while short > 0 && c.qty > 0 {
                take_one(&tx, &c)?;
                put_one(&tx, &c, deck, false)?;
                c.qty -= 1;
                short -= 1;
                out.made_real += 1;
            }
        }
        if short > 0 {
            let template = CopyRow {
                id: 0,
                scryfall_id: s.scryfall_id.clone(),
                location_id: deck,
                qty: 1,
                finish: "normal".into(),
                condition: None,
                lang: None,
                is_proxy: false,
                purchase_price: None,
                added_at: None,
            };
            put_n(&tx, &template, deck, false, short)?;
            out.added += short;
        }
    }
    tx.commit()?;
    Ok(out)
}

/// Where the chosen cards of a deck are to be ("Where are they?", several cards at once).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlaceTo {
    /// Here: real copies come from the boxes (never from another deck).
    Here,
    /// A proxy for each copy the deck is short of; real copies here stay.
    Proxy,
    /// Out of the deck: real copies go to a box, proxies are dropped. The list still asks for them.
    Box,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PlaceResult {
    /// Cards that changed.
    pub changed: i64,
    /// Cards that could not be as asked: no copy in a box (Here, Box), or a real copy here (Proxy).
    pub skipped: Vec<String>,
}

/// Puts several cards of a deck in one place. Basic lands are left alone (only decks track them).
pub fn set_place(conn: &mut Connection, deck: i64, oracle_ids: &[String], place: PlaceTo, to_box: Option<i64>) -> Result<PlaceResult> {
    let view = deck_view(conn, deck)?;
    // Checked before anything moves: a batch that stopped halfway could not be undone.
    if place == PlaceTo::Box
        && view.slots.iter().any(|s| s.here > 0 && oracle_ids.contains(&s.oracle_id) && !s.type_line.starts_with("Basic "))
    {
        let to = to_box.ok_or_else(|| Error::Other(tr("a real copy is still in the deck: choose the box it goes to").into()))?;
        if !places(conn)?.iter().any(|p| p.id == to && p.kind == "box") {
            return Err(Error::Other(tr("copies taken out of a deck go to a box").into()));
        }
    }
    let mut out = PlaceResult::default();
    let mut seen = HashSet::new();
    for s in view.slots.iter().filter(|s| oracle_ids.contains(&s.oracle_id) && !s.type_line.starts_with("Basic ")) {
        if !seen.insert(s.oracle_id.clone()) {
            continue; // in the main deck and the maybeboard: one card
        }
        let wanted: i64 = view.slots.iter().filter(|x| x.oracle_id == s.oracle_id).map(|x| x.qty).sum();
        let (real, proxies): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN cp.is_proxy THEN 0 ELSE cp.qty END), 0),
                    COALESCE(SUM(CASE WHEN cp.is_proxy THEN cp.qty ELSE 0 END), 0)
             FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
            params![deck, s.oracle_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let boxes: Vec<(i64, i64)> = s.elsewhere.iter().filter(|e| e.kind == "box").map(|e| (e.location_id, e.qty)).collect();
        match place {
            PlaceTo::Here => {
                let mut short = wanted - real;
                if short <= 0 {
                    continue;
                }
                let before = short;
                for (from, qty) in boxes {
                    for _ in 0..qty.min(short) {
                        bring_here(conn, deck, &s.oracle_id, from)?;
                        short -= 1;
                    }
                }
                out.changed += i64::from(short < before);
                if short > 0 {
                    out.skipped.push(s.name.clone());
                }
            }
            PlaceTo::Proxy => {
                let short = wanted - real - proxies;
                for _ in 0..short {
                    add_proxy(conn, deck, &s.oracle_id)?;
                }
                if short > 0 {
                    out.changed += 1;
                } else if proxies == 0 {
                    out.skipped.push(s.name.clone());
                }
            }
            PlaceTo::Box => {
                if real + proxies > 0 {
                    empty_out(conn, deck, &s.oracle_id, to_box)?;
                    out.changed += 1;
                }
                if real == 0 && boxes.is_empty() {
                    out.skipped.push(s.name.clone());
                }
            }
        }
    }
    Ok(out)
}

/// Takes every copy of a card out of a deck: real ones to `to_box`, proxies dropped.
fn empty_out(conn: &mut Connection, deck: i64, oracle_id: &str, to_box: Option<i64>) -> Result<()> {
    let tx = conn.transaction()?;
    let ids: Vec<i64> = tx
        .prepare(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
        )?
        .query_map(params![deck, oracle_id], |r| r.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for id in ids {
        let c = copy_row(&tx, id)?;
        tx.execute("DELETE FROM copy WHERE id = ?1", [id])?;
        if c.is_proxy {
            continue;
        }
        let to = to_box.ok_or_else(|| Error::Other(tr("a real copy is still in the deck: choose the box it goes to").into()))?;
        if location_kind(&tx, to)? != "box" {
            return Err(Error::Other(tr("copies taken out of a deck go to a box").into()));
        }
        put_n(&tx, &c, to, false, c.qty)?;
    }
    tx.commit()?;
    Ok(())
}

/// Several cards to the maybeboard or back to the main deck; commanders stay where they are.
pub fn set_boards(conn: &Connection, deck: i64, slots: &[i64], board: &str) -> Result<()> {
    if !matches!(board, "main" | "maybe") {
        return Err(Error::Other(format!("unknown board {board}")));
    }
    for id in slots {
        conn.execute(
            "UPDATE deck_slot SET board = ?1 WHERE id = ?2 AND deck_id = ?3 AND board <> 'commander' AND board <> ?1",
            params![board, id, deck],
        )?;
    }
    Ok(())
}

/// Deletes decks. Their real cards go to `to_box` when one is given, else they are deleted with the
/// deck; proxies and basic lands are dropped either way. Returns the copies moved.
pub fn delete_decks(conn: &mut Connection, ids: &[i64], to_box: Option<i64>) -> Result<i64> {
    let tx = conn.transaction()?;
    if let Some(b) = to_box {
        if location_kind(&tx, b)? != "box" {
            return Err(Error::Other(tr("a deck's cards go to a box").into()));
        }
    }
    let mut moved = 0;
    for &d in ids {
        if location_kind(&tx, d)? != "deck" {
            return Err(Error::Other(tr("only decks can be deleted here").into()));
        }
        if let Some(b) = to_box {
            let real: Vec<i64> = tx
                .prepare(
                    "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                     JOIN card c ON c.oracle_id = p.oracle_id
                     WHERE cp.location_id = ?1 AND NOT cp.is_proxy AND c.type_line NOT LIKE 'Basic %'",
                )?
                .query_map([d], |r| r.get(0))?
                .collect::<std::result::Result<Vec<_>, _>>()?;
            for id in real {
                let c = copy_row(&tx, id)?;
                tx.execute("DELETE FROM copy WHERE id = ?1", [id])?;
                put_n(&tx, &c, b, false, c.qty)?;
                moved += c.qty;
            }
        }
        tx.execute("DELETE FROM location WHERE id = ?1", [d])?;
    }
    tx.commit()?;
    Ok(moved)
}

/// Adds a card to the deck's list (one more copy wanted), without moving any copy: the card then
/// shows where it is (box, other deck, missing). Used by the deck-building suggestions.
pub fn add_to_list(conn: &Connection, deck: i64, oracle_id: &str, board: &str) -> Result<()> {
    conn.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
    let slot: Option<i64> = conn
        .query_row(
            "SELECT id FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board = ?3",
            params![deck, oracle_id, board],
            |r| r.get(0),
        )
        .optional()?;
    match slot {
        Some(id) => conn.execute("UPDATE deck_slot SET qty = qty + 1 WHERE id = ?1", [id])?,
        None => conn.execute(
            "INSERT INTO deck_slot (deck_id, oracle_id, qty, board) VALUES (?1, ?2, 1, ?3)",
            params![deck, oracle_id, board],
        )?,
    };
    Ok(())
}

/// "+ Add card" (one or several): each card is wanted `qty` more times in the main deck, then the
/// ones in `here` get real copies recorded in the deck (Warren has them there). Nothing moves out
/// of a box: "In a box" and "I don't have it" only change the list.
pub fn add_cards(conn: &mut Connection, deck: i64, items: &[(String, i64)], here: &[String]) -> Result<OwnedResult> {
    let tx = conn.transaction()?;
    tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
    for (oracle, qty) in items.iter().filter(|(_, q)| *q > 0) {
        let slot: Option<i64> = tx
            .query_row(
                "SELECT id FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board = 'main'",
                params![deck, oracle],
                |r| r.get(0),
            )
            .optional()?;
        match slot {
            Some(id) => tx.execute("UPDATE deck_slot SET qty = qty + ?2 WHERE id = ?1", params![id, qty])?,
            None => tx.execute("INSERT INTO deck_slot (deck_id, oracle_id, qty, board) VALUES (?1, ?2, ?3, 'main')", params![deck, oracle, qty])?,
        };
    }
    tx.commit()?;
    if here.is_empty() {
        return Ok(OwnedResult::default());
    }
    mark_owned(conn, deck, here, true)
}

/// Keeps a change tried in Recon: `outs` leave the list (card, copies), `ins` join it (card, copies).
/// Real copies taken out go to `to_box`; the cards that come in only join the list, and show where
/// they are (in a box…) until they are gathered. Everything is checked before anything changes.
pub fn keep_trial(conn: &mut Connection, deck: i64, outs: &[(String, i64)], ins: &[(String, i64)], to_box: Option<i64>) -> Result<()> {
    let view = deck_view(conn, deck)?;
    let main = |o: &str| view.slots.iter().find(|s| s.oracle_id == o && s.board == "main");
    for (o, _) in outs {
        let s = main(o).ok_or_else(|| Error::Other(tr("this card is no longer in the deck").into()))?;
        if s.here > 0 && to_box.is_none() && !s.type_line.starts_with("Basic ") {
            return Err(Error::Other(tr("a real copy is still in the deck: choose the box it goes to").into()));
        }
    }
    if let Some(b) = to_box {
        if location_kind(conn, b)? != "box" {
            return Err(Error::Other(tr("copies taken out of a deck go to a box").into()));
        }
    }
    for (o, n) in outs {
        let Some(s) = main(o) else { continue };
        if *n >= s.qty {
            remove_from_deck(conn, deck, o, to_box)?;
        } else {
            for _ in 0..*n {
                one_less(conn, deck, s.slot_id, to_box)?;
            }
        }
    }
    for (o, n) in ins {
        for _ in 0..*n {
            add_to_list(conn, deck, o, "main")?;
        }
    }
    Ok(())
}

/// The − button: the deck wants one copy fewer (never below one: removing is "Remove…").
/// When the deck then holds more than it wants, a proxy is dropped first, else one real copy
/// goes to `to_box` (a basic land is simply dropped).
pub fn one_less(conn: &mut Connection, deck: i64, slot_id: i64, to_box: Option<i64>) -> Result<RemoveResult> {
    let view = deck_view(conn, deck)?;
    let s = view.slots.iter().find(|s| s.slot_id == slot_id).ok_or_else(|| Error::Other(tr("this card is no longer in the deck").into()))?;
    if s.qty <= 1 {
        return Err(Error::Other(tr("one copy left: use Remove to take the card out").into()));
    }
    let basic = s.type_line.starts_with("Basic ");
    let tx = conn.transaction()?;
    tx.execute("UPDATE deck_slot SET qty = qty - 1 WHERE id = ?1", [slot_id])?;
    let mut out = RemoveResult { moved: 0, discarded: 0 };
    if s.here + s.proxies > s.qty - 1 {
        let id: i64 = tx.query_row(
            "SELECT cp.id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE cp.location_id = ?1 AND p.oracle_id = ?2 ORDER BY cp.is_proxy DESC, cp.id DESC LIMIT 1",
            params![deck, s.oracle_id],
            |r| r.get(0),
        )?;
        let c = copy_row(&tx, id)?;
        if c.is_proxy || basic {
            take_one(&tx, &c)?;
            out.discarded = 1;
        } else {
            let to = to_box.ok_or_else(|| Error::Other(tr("a real copy comes out of the deck: choose the box it goes to").into()))?;
            if location_kind(&tx, to)? != "box" {
                return Err(Error::Other(tr("copies taken out of a deck go to a box").into()));
            }
            take_one(&tx, &c)?;
            put_one(&tx, &c, to, false)?;
            out.moved = 1;
        }
    }
    tx.commit()?;
    Ok(out)
}

/// "I bought it": new real copies arrive in a deck or a box. In a deck they take the place of
/// proxies of the card there, and the list grows when it asked for fewer.
pub fn receive(conn: &mut Connection, to: i64, scryfall_id: &str, qty: i64, foil: bool) -> Result<MoveResult> {
    if qty < 1 {
        return Err(Error::Other(tr("nothing to add").into()));
    }
    let tx = conn.transaction()?;
    let kind = location_kind(&tx, to)?;
    let oracle = oracle_of(&tx, scryfall_id)?;
    let added_at: String = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| r.get(0))?;
    let template = CopyRow {
        id: 0,
        scryfall_id: scryfall_id.to_string(),
        location_id: to,
        qty: 1,
        finish: if foil { "foil" } else { "normal" }.into(),
        condition: None,
        lang: None,
        is_proxy: false,
        purchase_price: None,
        added_at: Some(added_at),
    };
    put_n(&tx, &template, to, false, qty)?;
    let r = if kind == "deck" {
        let proxies_removed = drop_surplus_proxies(&tx, to, &oracle)?;
        MoveResult { proxies_removed, added_to_list: grow_list(&tx, to, &oracle, scryfall_id)? }
    } else {
        MoveResult { proxies_removed: 0, added_to_list: false }
    };
    tx.commit()?;
    Ok(r)
}

/// Brings a list into a deck's list without moving copies: each card ends up wanted at least as
/// many times as the list says (a card already in the deck is not doubled). Cards for the
/// maybeboard are skipped when the deck already has them anywhere. Returns the cards added.
pub fn merge_into_list(conn: &mut Connection, deck: i64, items: &[(String, i64, String)]) -> Result<i64> {
    let tx = conn.transaction()?;
    tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
    let mut added = 0;
    for (oracle, qty, board) in items {
        let board = if board == "maybe" { "maybe" } else { "main" };
        let boards = if board == "maybe" { "'commander','main','maybe'" } else { "'commander','main'" };
        let have: i64 = tx.query_row(
            &format!("SELECT COALESCE(SUM(qty), 0) FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board IN ({boards})"),
            params![deck, oracle],
            |r| r.get(0),
        )?;
        let more = qty - have;
        if more <= 0 {
            continue;
        }
        let slot: Option<i64> = tx
            .query_row(
                "SELECT id FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board = ?3",
                params![deck, oracle, board],
                |r| r.get(0),
            )
            .optional()?;
        match slot {
            Some(id) => tx.execute("UPDATE deck_slot SET qty = qty + ?2 WHERE id = ?1", params![id, more])?,
            None => tx.execute(
                "INSERT INTO deck_slot (deck_id, oracle_id, qty, board) VALUES (?1, ?2, ?3, ?4)",
                params![deck, oracle, more, board],
            )?,
        };
        added += more;
    }
    tx.commit()?;
    Ok(added)
}

// ---------- Playmat ----------

#[derive(Debug, Serialize)]
pub struct PlayCard {
    pub oracle_id: String,
    pub scryfall_id: String,
    pub name: String,
    pub type_line: String,
    pub has_back: bool,
    pub commander: bool,
    pub qty: i64,
    pub cmc: f64,
    pub mana_cost: Option<String>,
    /// Makes mana (Scryfall's produced_mana): a non-land one sits with the lands on the playmat.
    pub makes_mana: bool,
}

#[derive(Debug, Serialize)]
pub struct PlayDeck {
    pub cards: Vec<PlayCard>,
    /// Tokens the deck's cards make (scryfall_id, name, type line).
    pub tokens: Vec<(String, String, Option<String>)>,
}

/// The deck as cards to play with: commanders and main deck (not the maybeboard).
pub fn play_deck(conn: &Connection, deck: i64) -> Result<PlayDeck> {
    let view = deck_view(conn, deck)?;
    let mut back = conn.prepare("SELECT back_normal IS NOT NULL OR back_small IS NOT NULL FROM printing WHERE scryfall_id = ?1")?;
    let mut mana = conn.prepare("SELECT produced_mana <> '' AND produced_mana <> '[]' FROM card WHERE oracle_id = ?1")?;
    let mut cards = Vec::new();
    for s in view.slots.iter().filter(|s| s.board != "maybe") {
        cards.push(PlayCard {
            makes_mana: mana.query_row([&s.oracle_id], |r| r.get::<_, Option<bool>>(0)).optional()?.flatten().unwrap_or(false),
            cmc: s.cmc,
            mana_cost: s.mana_cost.clone(),
            oracle_id: s.oracle_id.clone(),
            has_back: back.query_row([&s.scryfall_id], |r| r.get(0)).optional()?.unwrap_or(false),
            scryfall_id: s.scryfall_id.clone(),
            name: s.name.clone(),
            type_line: s.type_line.clone(),
            commander: s.board == "commander",
            qty: s.qty,
        });
    }
    let tokens = crate::stats::deck_stats(conn, deck, 0.0)?
        .tokens
        .into_iter()
        .map(|t| (t.scryfall_id, t.name, t.type_line))
        .collect();
    Ok(PlayDeck { cards, tokens })
}

pub fn deck_notes(conn: &Connection, deck: i64) -> Result<String> {
    Ok(conn
        .query_row("SELECT notes FROM deck WHERE location_id = ?1", [deck], |r| r.get(0))
        .optional()?
        .unwrap_or_default())
}

pub fn set_deck_notes(conn: &Connection, deck: i64, notes: &str) -> Result<()> {
    conn.execute("UPDATE deck SET notes = ?1 WHERE location_id = ?2 AND notes <> ?1", params![notes, deck])?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import::{Board, CsvRow, DeckLine};
    use crate::library;

    fn add(conn: &Connection, oracle: &str, name: &str, type_line: &str, identity: &str, printing: &str) {
        conn.execute(
            "INSERT OR IGNORE INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity,
                produced_mana, keywords, game_changer, faces, tokens, updated_at)
             VALUES (?1, ?2, 'normal', 2, ?3, ?4, ?4, '', '[]', 0, '[]', '[]', 0)",
            params![oracle, name, type_line, identity],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang,
                artist, raw, updated_at)
             VALUES (?1, ?2, 'SET', 'Set', '1', 'rare', 'en', 'Some Artist', '{}', 0)",
            params![printing, oracle],
        )
        .unwrap();
    }

    fn line(name: &str, qty: i64, board: Board) -> DeckLine {
        DeckLine { line: 1, qty, name: name.into(), set: None, collector_number: None, finish: "normal".into(), board }
    }

    fn csv(id: &str, qty: i64) -> CsvRow {
        CsvRow {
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
        }
    }

    fn slot<'a>(v: &'a DeckView, name: &str) -> &'a SlotView {
        v.slots.iter().find(|s| s.name == name).unwrap()
    }

    #[test]
    fn a_trial_is_kept_whole_or_not_at_all() {
        let (mut conn, rata, _, box_id) = setup();
        let one = |o: &str| vec![(o.to_string(), 1)];
        assert!(keep_trial(&mut conn, rata, &one("o-sheo"), &one("o-signet"), None).is_err(), "a real copy needs a box");
        assert!(deck_view(&conn, rata).unwrap().slots.iter().all(|s| s.oracle_id != "o-signet"), "nothing changed");
        keep_trial(&mut conn, rata, &one("o-sheo"), &one("o-signet"), Some(box_id)).unwrap();
        let v = deck_view(&conn, rata).unwrap();
        assert!(v.slots.iter().all(|s| s.oracle_id != "o-sheo"));
        assert_eq!(slot(&v, "Arcane Signet").status, Status::InBox, "only listed until it is gathered");
    }

    /// Two decks that both list Sheoldred and Sol Ring; one Sol Ring and one Arcane Signet in a box.
    fn setup() -> (Connection, i64, i64, i64) {
        let mut conn = db::open_in_memory().unwrap();
        add(&conn, "o-rata", "Ratadrabik of Urborg", "Legendary Creature — Zombie Wizard", "WB", "p-rata");
        add(&conn, "o-sheo", "Sheoldred, Whispering One", "Legendary Creature — Phyrexian Praetor", "B", "p-sheo");
        add(&conn, "o-sol", "Sol Ring", "Artifact", "", "p-sol");
        add(&conn, "o-signet", "Arcane Signet", "Artifact", "", "p-signet");
        let rata = library::replace_deck(
            &mut conn,
            "Ratadrabik",
            &[
                (line("Ratadrabik of Urborg", 1, Board::Commander), "p-rata".into()),
                (line("Sheoldred, Whispering One", 1, Board::Main), "p-sheo".into()),
                (line("Sol Ring", 1, Board::Main), "p-sol".into()),
            ],
        )
        .unwrap();
        let other = library::replace_deck(
            &mut conn,
            "Other",
            &[
                (line("Sheoldred, Whispering One", 1, Board::Main), "p-sheo".into()),
                (line("Sol Ring", 1, Board::Main), "p-sol".into()),
                (line("Arcane Signet", 1, Board::Main), "p-signet".into()),
            ],
        )
        .unwrap();
        let (red, _) = library::replace_box(&mut conn, "Red", &[csv("p-sol", 1), csv("p-signet", 1)]).unwrap();
        // Sort out the shared cards: one real Sheoldred and one real Sol Ring, both in Ratadrabik.
        for oracle in ["o-sheo", "o-sol"] {
            library::resolve_shared(
                &mut conn,
                oracle,
                &[
                    library::DeckDecision { deck_id: rata, holding: library::Holding::Real },
                    library::DeckDecision { deck_id: other, holding: library::Holding::Absent },
                ],
            )
            .unwrap();
        }
        // Signet: the deck import put one in "Other"; take it out so the box one is the only copy.
        conn.execute(
            "DELETE FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-signet'",
            [other],
        )
        .unwrap();
        (conn, rata, other, red)
    }

    #[test]
    fn statuses_and_tiles() {
        let (conn, rata, other, _) = setup();
        let v = deck_view(&conn, other).unwrap();
        assert_eq!(slot(&v, "Sheoldred, Whispering One").status, Status::OtherDeck);
        assert_eq!(slot(&v, "Sheoldred, Whispering One").elsewhere[0].name, "Ratadrabik");
        // Sol Ring: one in a box and one in Ratadrabik; the box comes first since it can be pulled.
        let sol = slot(&v, "Sol Ring");
        assert_eq!(sol.status, Status::InBox);
        assert_eq!(sol.elsewhere.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Red", "Ratadrabik"]);
        assert_eq!(slot(&v, "Arcane Signet").status, Status::InBox);

        let tiles = deck_tiles(&conn).unwrap();
        let t = tiles.iter().find(|t| t.id == rata).unwrap();
        assert_eq!((t.cards, t.in_box, t.other_deck, t.missing), (3, 0, 0, 0));
        assert_eq!(t.color_identity, "WB");
        assert_eq!(t.commanders[0].artist.as_deref(), Some("Some Artist"));
        let t = tiles.iter().find(|t| t.id == other).unwrap();
        assert_eq!((t.cards, t.in_box, t.other_deck, t.missing), (3, 2, 1, 0));
        assert_eq!(t.color_identity, "B", "no commander: identity of every card");
    }

    #[test]
    fn moves_and_proxies() {
        let (mut conn, rata, other, red) = setup();

        // A proxy Sheoldred in Other, then the real one arrives: the proxy goes.
        add_proxy(&mut conn, other, "o-sheo").unwrap();
        assert_eq!(slot(&deck_view(&conn, other).unwrap(), "Sheoldred, Whispering One").status, Status::Proxy);
        let r = bring_here(&mut conn, other, "o-sheo", rata).unwrap();
        assert_eq!(r.proxies_removed, 1);
        let v = deck_view(&conn, other).unwrap();
        let s = slot(&v, "Sheoldred, Whispering One");
        assert_eq!((s.status, s.here, s.proxies), (Status::Here, 1, 0));
        assert_eq!(slot(&deck_view(&conn, rata).unwrap(), "Sheoldred, Whispering One").status, Status::OtherDeck);

        // Pull Sol Ring from the box: the box row (qty 1) disappears.
        bring_here(&mut conn, other, "o-sol", red).unwrap();
        assert_eq!(slot(&deck_view(&conn, other).unwrap(), "Sol Ring").status, Status::Here);
        let in_red: i64 = conn
            .query_row("SELECT COUNT(*) FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-sol'", [red], |r| r.get(0))
            .unwrap();
        assert_eq!(in_red, 0);
        assert!(bring_here(&mut conn, other, "o-sol", red).is_err(), "nothing left to pull");

        // The deck's card sheet: the real copy here becomes a proxy, then real again.
        set_proxy_in_deck(&mut conn, other, "o-sol", true).unwrap();
        assert_eq!(slot(&deck_view(&conn, other).unwrap(), "Sol Ring").status, Status::Proxy);
        assert!(set_proxy_in_deck(&mut conn, other, "o-sol", true).is_err(), "no real copy left here");
        set_proxy_in_deck(&mut conn, other, "o-sol", false).unwrap();
        assert_eq!(slot(&deck_view(&conn, other).unwrap(), "Sol Ring").status, Status::Here);

        // Moving a copy back to the box by its row id.
        let id: i64 = conn
            .query_row("SELECT id FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-sol'", [other], |r| r.get(0))
            .unwrap();
        move_copy(&mut conn, id, red).unwrap();
        assert!(move_copy(&mut conn, id, red).is_err(), "the row was used up");

        // The proxy toggle splits one copy off a row of two.
        let (box2, _) = library::replace_box(&mut conn, "Blue", &[csv("p-signet", 2)]).unwrap();
        let id: i64 = conn.query_row("SELECT id FROM copy WHERE location_id = ?1", [box2], |r| r.get(0)).unwrap();
        set_proxy(&mut conn, id, true).unwrap();
        let rows: Vec<(i64, bool)> = conn
            .prepare("SELECT qty, is_proxy FROM copy WHERE location_id = ?1 ORDER BY is_proxy")
            .unwrap()
            .query_map([box2], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(rows, vec![(1, false), (1, true)]);
        assert_eq!(places(&conn).unwrap().len(), 4);
    }

    #[test]
    fn card_moved_into_a_deck_that_does_not_list_it_shows_up() {
        let (mut conn, rata, _, red) = setup();
        // Arcane Signet is in box Red; Ratadrabik's list does not ask for it.
        let id: i64 = conn
            .query_row("SELECT id FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-signet'", [red], |r| r.get(0))
            .unwrap();
        move_copy(&mut conn, id, rata).unwrap();
        let v = deck_view(&conn, rata).unwrap();
        let s = v.slots.iter().find(|s| s.name == "Arcane Signet").expect("the moved card is listed in the deck");
        assert_eq!((s.status, s.qty, s.board.as_str()), (Status::Here, 1, "main"));

        // A second Sol Ring into a deck that lists one: the slot grows instead of hiding the copy.
        let (b, _) = library::replace_box(&mut conn, "Blue", &[csv("p-sol", 1)]).unwrap();
        let id: i64 = conn.query_row("SELECT id FROM copy WHERE location_id = ?1", [b], |r| r.get(0)).unwrap();
        assert!(move_copy(&mut conn, id, rata).unwrap().added_to_list);
        let v = deck_view(&conn, rata).unwrap();
        let sol: Vec<_> = v.slots.iter().filter(|s| s.name == "Sol Ring").collect();
        assert_eq!((sol.len(), sol[0].qty, sol[0].here), (1, 2, 2));

        // A move that the list already covers leaves the list alone.
        let id: i64 = conn
            .query_row("SELECT id FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-signet'", [rata], |r| r.get(0))
            .unwrap();
        move_copy(&mut conn, id, red).unwrap();
        let r = bring_here(&mut conn, rata, "o-signet", red).unwrap();
        assert!(!r.added_to_list);
    }

    #[test]
    fn remove_from_deck_moves_real_copies_out() {
        let (mut conn, rata, other, red) = setup();
        // Not physically there (Sheoldred is in Ratadrabik): only the list changes.
        let r = remove_from_deck(&mut conn, other, "o-sheo", None).unwrap();
        assert_eq!((r.moved, r.discarded), (0, 0));
        assert!(deck_view(&conn, other).unwrap().slots.iter().all(|s| s.name != "Sheoldred, Whispering One"));

        // A real copy is there: refused without a box, and nothing changes.
        assert!(remove_from_deck(&mut conn, rata, "o-sol", None).is_err());
        assert!(deck_view(&conn, rata).unwrap().slots.iter().any(|s| s.name == "Sol Ring"));

        // With a box, plus a proxy: the real one goes to the box, the proxy is dropped.
        add_proxy(&mut conn, rata, "o-sol").unwrap();
        let r = remove_from_deck(&mut conn, rata, "o-sol", Some(red)).unwrap();
        assert_eq!((r.moved, r.discarded), (1, 1));
        let in_red: i64 = conn
            .query_row("SELECT SUM(qty) FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-sol'", [red], |r| r.get(0))
            .unwrap();
        assert_eq!(in_red, 2);
        let left: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE cp.location_id = ?1 AND p.oracle_id = 'o-sol'",
                [rata],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0);
        // A deck is not a valid destination.
        assert!(remove_from_deck(&mut conn, rata, "o-sheo", Some(other)).is_err());
    }

    #[test]
    fn gather_from_a_box() {
        let (mut conn, _rata, other, red) = setup();
        let v = deck_view(&conn, other).unwrap();
        let signet = slot(&v, "Arcane Signet");
        assert_eq!((signet.here, signet.elsewhere.iter().any(|e| e.location_id == red)), (0, true));
        // Asking for three: only the one the deck needs comes; a card not in that box is skipped.
        let r = gather(&mut conn, other, &[("o-signet".into(), red, 3), ("o-sheo".into(), red, 1)]).unwrap();
        assert_eq!(r.moved, 1);
        assert_eq!(slot(&deck_view(&conn, other).unwrap(), "Arcane Signet").here, 1);
    }

    #[test]
    fn add_cards_and_one_less() {
        let (mut conn, rata, other, red) = setup();
        add(&conn, "o-cult", "Cultivate", "Sorcery", "G", "p-cult");
        add(&conn, "o-rats", "Relentless Rats", "Creature — Rat", "B", "p-rats");
        // Cultivate: here (two copies); Arcane Signet (a copy in a box): "Here" records another one;
        // Relentless Rats: not owned, the list only.
        let items: Vec<(String, i64)> = [("o-cult", 2), ("o-signet", 1), ("o-rats", 3)].iter().map(|(o, q)| (o.to_string(), *q)).collect();
        let here: Vec<String> = ["o-cult", "o-signet"].iter().map(|s| s.to_string()).collect();
        let r = add_cards(&mut conn, other, &items, &here).unwrap();
        // Arcane Signet was already on the list once: "Here" covers both copies now wanted.
        assert_eq!(r.added, 4);
        let v = deck_view(&conn, other).unwrap();
        assert_eq!((slot(&v, "Cultivate").qty, slot(&v, "Cultivate").here), (2, 2));
        assert_eq!((slot(&v, "Arcane Signet").qty, slot(&v, "Arcane Signet").here), (2, 2));
        assert_eq!((slot(&v, "Relentless Rats").qty, slot(&v, "Relentless Rats").here), (3, 0));

        // −: Rats only on the list, nothing to take out.
        let rats = slot(&v, "Relentless Rats").slot_id;
        assert_eq!(one_less(&mut conn, other, rats, None).unwrap().moved, 0);
        // −: Cultivate is here twice, so one real copy goes to a box (refused without one).
        let cult = slot(&v, "Cultivate").slot_id;
        assert!(one_less(&mut conn, other, cult, None).is_err());
        assert_eq!(one_less(&mut conn, other, cult, Some(red)).unwrap().moved, 1);
        let v = deck_view(&conn, other).unwrap();
        assert_eq!((slot(&v, "Cultivate").qty, slot(&v, "Cultivate").here, slot(&v, "Relentless Rats").qty), (1, 1, 2));
        // Never below one.
        assert!(one_less(&mut conn, other, cult, Some(red)).is_err());
        // The commander added again goes to the main deck, not to the commander's count.
        let cmd = deck_view(&conn, rata).unwrap().slots.into_iter().find(|s| s.board == "commander").unwrap();
        add_cards(&mut conn, rata, &[(cmd.oracle_id.clone(), 1)], &[]).unwrap();
        let v = deck_view(&conn, rata).unwrap();
        let qty = |b: &str| v.slots.iter().filter(|s| s.oracle_id == cmd.oracle_id && s.board == b).map(|s| s.qty).sum::<i64>();
        assert_eq!((qty("commander"), qty("main")), (1, 1));
    }

    #[test]
    fn receive_in_a_deck_replaces_proxies() {
        let (mut conn, rata, _other, red) = setup();
        add(&conn, "o-cult", "Cultivate", "Sorcery", "G", "p-cult");
        add_to_list(&conn, rata, "o-cult", "main").unwrap();
        add_proxy(&mut conn, rata, "o-cult").unwrap();
        let r = receive(&mut conn, rata, "p-cult", 1, true).unwrap();
        assert_eq!((r.proxies_removed, r.added_to_list), (1, false));
        let s = deck_view(&conn, rata).unwrap().slots.into_iter().find(|s| s.oracle_id == "o-cult").unwrap();
        assert_eq!((s.qty, s.here, s.proxies), (1, 1, 0));
        // A second one: the list grows. In a box: just recorded.
        assert!(receive(&mut conn, rata, "p-cult", 1, false).unwrap().added_to_list);
        receive(&mut conn, red, "p-cult", 2, false).unwrap();
        let in_red: i64 = conn.query_row("SELECT qty FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-cult'", [red], |r| r.get(0)).unwrap();
        assert_eq!(in_red, 2);
        let when: String = conn.query_row("SELECT added_at FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-cult'", [red], |r| r.get(0)).unwrap();
        assert!(when.ends_with('Z') && when.contains('T'), "{when}");
    }

    #[test]
    fn several_cards_change_place() {
        let (mut conn, _, other, red) = setup();
        add(&conn, "o-cult", "Cultivate", "Sorcery", "G", "p-cult");
        add_to_list(&conn, other, "o-cult", "main").unwrap();
        let ids: Vec<String> = ["o-cult", "o-signet"].iter().map(|s| s.to_string()).collect();
        let st = |conn: &Connection, n: &str| slot(&deck_view(conn, other).unwrap(), n).status;
        assert_eq!(st(&conn, "Arcane Signet"), Status::InBox, "listed, and a copy is in the red box");

        let r = set_place(&mut conn, other, &ids, PlaceTo::Here, None).unwrap();
        assert_eq!((r.changed, r.skipped), (1, vec!["Cultivate".to_string()]));
        assert_eq!(st(&conn, "Arcane Signet"), Status::Here);

        let r = set_place(&mut conn, other, &ids, PlaceTo::Proxy, None).unwrap();
        assert_eq!((r.changed, r.skipped), (1, vec!["Arcane Signet".to_string()]), "a real copy here stays real");
        assert_eq!((st(&conn, "Cultivate"), st(&conn, "Arcane Signet")), (Status::Proxy, Status::Here));

        assert!(set_place(&mut conn, other, &ids, PlaceTo::Box, None).is_err(), "the real copy needs a box");
        let r = set_place(&mut conn, other, &ids, PlaceTo::Box, Some(red)).unwrap();
        assert_eq!((r.changed, r.skipped), (2, vec!["Cultivate".to_string()]));
        assert_eq!((st(&conn, "Cultivate"), st(&conn, "Arcane Signet")), (Status::Missing, Status::InBox));

        let slots: Vec<i64> = deck_view(&conn, other).unwrap().slots.iter().map(|s| s.slot_id).collect();
        let boards = |conn: &Connection| -> Vec<String> { deck_view(conn, other).unwrap().slots.into_iter().map(|s| s.board).collect() };
        let commanders = boards(&conn).iter().filter(|b| *b == "commander").count();
        set_boards(&conn, other, &slots, "maybe").unwrap();
        assert!(boards(&conn).iter().all(|b| b == "maybe" || b == "commander"));
        assert_eq!(boards(&conn).iter().filter(|b| *b == "commander").count(), commanders);
        assert!(set_boards(&conn, other, &slots, "commander").is_err());
    }

    #[test]
    fn mark_owned_and_delete_decks() {
        let (mut conn, rata, other, red) = setup();
        add(&conn, "o-cult", "Cultivate", "Sorcery", "G", "p-cult");
        add(&conn, "o-stp", "Swords to Plowshares", "Instant", "W", "p-stp");
        add_to_list(&conn, other, "o-cult", "main").unwrap();
        add_to_list(&conn, other, "o-stp", "main").unwrap();
        add_proxy(&mut conn, other, "o-stp").unwrap();
        let ids: Vec<String> = ["o-cult", "o-stp", "o-signet"].iter().map(|s| s.to_string()).collect();
        let r = mark_owned(&mut conn, other, &ids, false).unwrap();
        assert_eq!((r.added, r.made_real), (1, 1));
        assert_eq!(r.skipped, vec!["Arcane Signet".to_string()], "the box's copy is not counted twice");
        let v = deck_view(&conn, other).unwrap();
        assert_eq!((slot(&v, "Cultivate").here, slot(&v, "Swords to Plowshares").here, slot(&v, "Swords to Plowshares").proxies), (1, 1, 0));
        assert_eq!(mark_owned(&mut conn, other, &ids, false).unwrap().added, 0, "nothing left to mark");

        // Deleting: real cards to the box, or with the deck.
        assert!(delete_decks(&mut conn, &[red], None).is_err(), "a box is not a deck");
        assert_eq!(delete_decks(&mut conn, &[rata], Some(red)).unwrap(), 3);
        let in_red = |conn: &Connection, o: &str| -> i64 {
            conn.query_row(
                "SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE cp.location_id = ?1 AND p.oracle_id = ?2",
                params![red, o],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!((in_red(&conn, "o-sheo"), in_red(&conn, "o-sol")), (1, 2));
        assert_eq!(delete_decks(&mut conn, &[other], None).unwrap(), 0);
        let decks: i64 = conn.query_row("SELECT COUNT(*) FROM location WHERE kind = 'deck'", [], |r| r.get(0)).unwrap();
        assert_eq!(decks, 0);
        assert_eq!(in_red(&conn, "o-cult"), 0, "deleted with its deck");
    }

    #[test]
    fn repair_lists_copies_moved_before_the_fix() {
        let (conn, rata, _, red) = setup();
        // What the bug left behind: a copy in a deck whose list does not name the card.
        conn.execute("UPDATE copy SET location_id = ?1 WHERE location_id = ?2 AND scryfall_id = 'p-signet'", [rata, red])
            .unwrap();
        conn.execute_batch(crate::db::MIGRATIONS[2]).unwrap();
        let v = deck_view(&conn, rata).unwrap();
        assert_eq!(v.slots.iter().find(|s| s.name == "Arcane Signet").unwrap().status, Status::Here);
        // Running it again adds nothing.
        conn.execute_batch(crate::db::MIGRATIONS[2]).unwrap();
        assert_eq!(deck_view(&conn, rata).unwrap().slots.len(), 4);
    }

    #[test]
    fn pull_everything_from_boxes() {
        let mut conn = db::open_in_memory().unwrap();
        add(&conn, "o-sol", "Sol Ring", "Artifact", "", "p-sol");
        add(&conn, "o-elf", "Llanowar Elves", "Creature — Elf Druid", "G", "p-elf");
        add(&conn, "o-opt", "Opt", "Instant", "U", "p-opt");
        library::replace_box(&mut conn, "Box", &[csv("p-sol", 1), csv("p-elf", 3)]).unwrap();
        // A planned deck (EDHREC list): nothing is in it yet.
        let deck = library::replace_deck_with(
            &mut conn,
            "Deck",
            &[
                (line("Sol Ring", 1, Board::Main), "p-sol".into()),
                (line("Llanowar Elves", 2, Board::Main), "p-elf".into()),
                (line("Opt", 1, Board::Main), "p-opt".into()),
            ],
            false,
        )
        .unwrap();
        let r = pull_from_boxes(&mut conn, deck).unwrap();
        assert_eq!(r.moved, 3, "1 Sol Ring + 2 Elves; Opt is nowhere");
        let v = deck_view(&conn, deck).unwrap();
        let st = |n: &str| v.slots.iter().find(|s| s.name == n).unwrap().status;
        assert_eq!((st("Sol Ring"), st("Llanowar Elves"), st("Opt")), (Status::Here, Status::Here, Status::Missing));
        assert_eq!(pull_from_boxes(&mut conn, deck).unwrap().moved, 0, "nothing left to pull");
    }

    #[test]
    fn merge_a_list_into_a_deck() {
        let mut conn = db::open_in_memory().unwrap();
        add(&conn, "o-sol", "Sol Ring", "Artifact", "", "p-sol");
        add(&conn, "o-elf", "Llanowar Elves", "Creature — Elf Druid", "G", "p-elf");
        add(&conn, "o-opt", "Opt", "Instant", "U", "p-opt");
        let deck = library::replace_deck_with(&mut conn, "Deck", &[(line("Sol Ring", 1, Board::Main), "p-sol".into())], false)
            .unwrap();
        let items = |v: &[(&str, i64, &str)]| v.iter().map(|(o, q, b)| (o.to_string(), *q, b.to_string())).collect::<Vec<_>>();
        let n = merge_into_list(&mut conn, deck, &items(&[("o-sol", 1, "main"), ("o-elf", 2, "main"), ("o-opt", 1, "maybe")])).unwrap();
        assert_eq!(n, 3, "Sol Ring already there; 2 Elves; Opt to the maybeboard");
        assert_eq!(merge_into_list(&mut conn, deck, &items(&[("o-elf", 3, "main"), ("o-sol", 1, "maybe")])).unwrap(), 1);
        let v = deck_view(&conn, deck).unwrap();
        let qty = |n: &str| v.slots.iter().filter(|s| s.name == n).map(|s| s.qty).sum::<i64>();
        assert_eq!((qty("Sol Ring"), qty("Llanowar Elves"), qty("Opt")), (1, 3, 1));
        assert!(v.slots.iter().all(|s| s.status == Status::Missing || s.name != "Llanowar Elves"), "nothing moved");
    }

    #[test]
    fn make_commander_and_choose_printing() {
        let (conn, rata, _, _) = setup();
        let v = deck_view(&conn, rata).unwrap();
        let sheo = slot(&v, "Sheoldred, Whispering One").slot_id;
        let boards = || {
            let v = deck_view(&conn, rata).unwrap();
            let b = |n: &str| slot(&v, n).board.clone();
            (b("Ratadrabik of Urborg"), b("Sheoldred, Whispering One"))
        };
        set_slot_board(&conn, rata, sheo, "commander", true).unwrap();
        assert_eq!(boards(), ("commander".into(), "commander".into()), "partner: both lead");
        set_slot_board(&conn, rata, sheo, "main", false).unwrap();
        set_slot_board(&conn, rata, sheo, "commander", false).unwrap();
        assert_eq!(boards(), ("main".into(), "commander".into()), "replaces the commander");
        assert!(set_slot_board(&conn, rata, sheo, "sideboard", false).is_err());

        // A chosen printing wins over the copy here; another card's printing is refused.
        add(&conn, "o-sheo", "Sheoldred, Whispering One", "Legendary Creature — Phyrexian Praetor", "B", "p-sheo-2");
        set_slot_printing(&conn, rata, sheo, Some("p-sheo-2")).unwrap();
        assert_eq!(slot(&deck_view(&conn, rata).unwrap(), "Sheoldred, Whispering One").scryfall_id, "p-sheo-2");
        assert!(set_slot_printing(&conn, rata, sheo, Some("p-sol")).is_err());
        set_slot_printing(&conn, rata, sheo, None).unwrap();
        assert_eq!(slot(&deck_view(&conn, rata).unwrap(), "Sheoldred, Whispering One").scryfall_id, "p-sheo");
    }
}
