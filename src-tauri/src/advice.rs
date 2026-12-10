//! Deck-building help: EDHREC's suggestions for a commander, matched against the collection
//! (owned or not, where the copies are, already in the deck), with each card's roles; and the
//! combos Commander Spellbook finds in a deck.

use crate::error::{Error, Result};
use crate::scryfall::Identifier;
use crate::tags::{self, Tags};
use crate::web::{self, Combo, Combos};
use crate::{db, AppState};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::HashMap;

fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, Connection>> {
    state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))
}

/// EDHREC sections that repeat cards from the type sections.
const SUMMARY_SECTIONS: [&str; 3] = ["New Cards", "Top Cards", "High Lift Cards"];

#[derive(Debug, Clone, Serialize)]
pub struct Suggestion {
    pub name: String,
    pub oracle_id: Option<String>,
    pub scryfall_id: Option<String>,
    pub type_line: String,
    pub cmc: f64,
    /// EDHREC section: Creatures, Instants, Mana Artifacts, Lands...
    pub section: String,
    /// Share of this commander's decks that run it (0–100).
    pub inclusion: f64,
    pub synergy: f64,
    /// Also in EDHREC's "Top Cards" / "High Lift Cards" / "New Cards".
    pub top: bool,
    pub in_deck: bool,
    /// Real copies owned, those in storage boxes, and decks holding the others.
    pub owned: i64,
    pub in_boxes: i64,
    pub in_decks: Vec<String>,
    /// ramp, draw, removal, board-wipe (Scryfall's tags).
    pub roles: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestions {
    pub commanders: Vec<String>,
    pub num_decks: i64,
    pub url: String,
    pub cards: Vec<Suggestion>,
    /// False until the role lists have been downloaded.
    pub roles_known: bool,
    /// The deck's current tally (when suggestions are for a deck).
    pub tally: Option<Tally>,
}

/// How many cards a deck has of each kind, against a usual Commander skeleton.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Tally {
    pub cards: i64,
    pub lands: i64,
    pub ramp: i64,
    pub draw: i64,
    pub removal: i64,
    pub board_wipe: i64,
}

/// Usual targets: about 36 lands, 10 ramp, 10 card draw, 8 to 10 removal, 2 to 3 board wipes.
pub const SKELETON: [(&str, i64); 5] = [("lands", 36), ("ramp", 10), ("draw", 10), ("removal", 9), ("board_wipe", 2)];

pub fn tally(tags: &Tags, cards: &[(String, String, i64)]) -> Tally {
    let mut t = Tally::default();
    for (oracle, type_line, qty) in cards {
        t.cards += qty;
        if type_line.split(" // ").next().unwrap_or("").contains("Land") {
            t.lands += qty;
            continue; // a land that ramps or draws is counted as a land
        }
        let has = |r: &str| tags.has(r, oracle) == Some(true);
        if has(tags::RAMP) {
            t.ramp += qty;
        }
        if has(tags::DRAW) {
            t.draw += qty;
        }
        if has(tags::BOARD_WIPE) {
            t.board_wipe += qty;
        } else if has(tags::REMOVAL) {
            t.removal += qty;
        }
    }
    t
}

fn deck_tally(conn: &Connection, tags: &Tags, deck: i64) -> Result<Tally> {
    let mut st = conn.prepare(
        "SELECT s.oracle_id, c.type_line, s.qty FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         WHERE s.deck_id = ?1 AND s.board <> 'maybe'",
    )?;
    let rows = st
        .query_map([deck], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(tally(tags, &rows))
}

/// Where the real copies of a card are: (in boxes, total, deck names).
fn holdings(conn: &Connection, oracle: &str) -> Result<(i64, i64, Vec<String>)> {
    let mut st = conn.prepare(
        "SELECT l.kind, l.name, SUM(cp.qty) FROM copy cp
         JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
         WHERE p.oracle_id = ?1 AND NOT cp.is_proxy GROUP BY l.id ORDER BY l.name",
    )?;
    let (mut boxes, mut total, mut decks) = (0, 0, Vec::new());
    for row in st.query_map([oracle], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
        let (kind, name, q) = row?;
        total += q;
        if kind == "box" {
            boxes += q;
        } else {
            decks.push(name);
        }
    }
    Ok((boxes, total, decks))
}

fn oracle_by_name(conn: &Connection, name: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT oracle_id FROM card WHERE name = ?1 OR name LIKE ?1 || ' // %' ORDER BY name = ?1 DESC LIMIT 1",
            [name],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn roles(tags: &Tags, oracle: &str) -> Vec<String> {
    tags::ROLES.iter().filter(|r| tags.has(r, oracle) == Some(true)).map(|r| r.to_string()).collect()
}

/// EDHREC's suggestions for these commanders. With `deck`, cards already in it are marked.
/// Cards the database does not know are fetched from Scryfall (in batches) so they can be shown.
pub async fn suggestions(state: &AppState, commanders: &[String], deck: Option<i64>) -> Result<Suggestions> {
    let page = web::edhrec_page(state, commanders).await?;

    // One entry per card: its type section, flagged when it also appears in a summary section.
    let mut order: Vec<(String, web::EdhrecCard, bool)> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let summary = |h: &str| SUMMARY_SECTIONS.contains(&h);
    for pass in [false, true] {
        for s in page.sections.iter().filter(|s| summary(&s.header) == pass) {
            for c in &s.cards {
                match seen.get(&c.name) {
                    Some(&i) => order[i].2 |= pass,
                    None => {
                        seen.insert(c.name.clone(), order.len());
                        let section = if pass { "Other".to_string() } else { s.header.clone() };
                        order.push((section, c.clone(), pass));
                    }
                }
            }
        }
    }

    // Fetch unknown cards from Scryfall.
    let unknown: Vec<Identifier> = {
        let conn = lock(state)?;
        let mut v = Vec::new();
        for (_, c, _) in &order {
            if oracle_by_name(&conn, &c.name)?.is_none() {
                v.push(match &c.id {
                    Some(id) => Identifier::Id { id: id.clone() },
                    None => Identifier::Name { name: c.name.clone() },
                });
            }
        }
        v
    };
    if !unknown.is_empty() {
        let lookup = state.scryfall.collection(&unknown).await?;
        db::store_cards(&mut *lock(state)?, &lookup.cards)?;
    }

    let conn = lock(state)?;
    let tags = Tags::load(&conn)?;
    let mut cards = Vec::new();
    for (section, c, top) in order {
        let oracle = oracle_by_name(&conn, &c.name)?;
        let mut s = Suggestion {
            name: c.name.clone(),
            scryfall_id: None,
            type_line: String::new(),
            cmc: 0.0,
            section,
            inclusion: if c.potential_decks > 0 { 100.0 * c.num_decks as f64 / c.potential_decks as f64 } else { 0.0 },
            synergy: c.synergy,
            top,
            in_deck: false,
            owned: 0,
            in_boxes: 0,
            in_decks: Vec::new(),
            roles: Vec::new(),
            oracle_id: None,
        };
        if let Some(o) = &oracle {
            let (name, type_line, cmc): (String, String, f64) =
                conn.query_row("SELECT name, type_line, cmc FROM card WHERE oracle_id = ?1", [o], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
            s.name = name;
            s.type_line = type_line;
            s.cmc = cmc;
            // The printing to show: one owned, else EDHREC's, else any.
            s.scryfall_id = conn
                .query_row(
                    "SELECT p.scryfall_id FROM printing p LEFT JOIN copy cp ON cp.scryfall_id = p.scryfall_id
                     WHERE p.oracle_id = ?1
                     ORDER BY cp.id IS NULL, p.scryfall_id = ?2 DESC, p.lang = 'en' DESC LIMIT 1",
                    params![o, c.id],
                    |r| r.get(0),
                )
                .optional()?;
            let (boxes, total, decks) = holdings(&conn, o)?;
            s.in_boxes = boxes;
            s.owned = total;
            s.in_decks = decks;
            s.roles = roles(&tags, o);
            if let Some(d) = deck {
                s.in_deck = conn.query_row(
                    "SELECT EXISTS (SELECT 1 FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board <> 'maybe')",
                    params![d, o],
                    |r| r.get(0),
                )?;
            }
        }
        s.oracle_id = oracle;
        cards.push(s);
    }
    Ok(Suggestions {
        commanders: commanders.to_vec(),
        num_decks: page.num_decks,
        url: page.url,
        cards,
        roles_known: tags::ROLES.iter().all(|r| tags.known(r)),
        tally: match deck {
            Some(d) => Some(deck_tally(&conn, &tags, d)?),
            None => None,
        },
    })
}

/// A deck's commanders and main-deck card names (no maybeboard, no basic lands), for the combo search.
pub fn combo_lists(conn: &Connection, deck: i64) -> Result<(Vec<String>, Vec<String>)> {
    let mut st = conn.prepare(
        "SELECT c.name, s.board FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         WHERE s.deck_id = ?1 AND s.board <> 'maybe' AND c.type_line NOT LIKE 'Basic %' ORDER BY c.name",
    )?;
    let (mut cmd, mut main) = (Vec::new(), Vec::new());
    for row in st.query_map([deck], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (n, b) = row?;
        if b == "commander" {
            cmd.push(n)
        } else {
            main.push(n)
        }
    }
    Ok((cmd, main))
}

#[derive(Debug, Clone, Serialize)]
pub struct ComboCard {
    pub name: String,
    pub owned: i64,
    pub in_boxes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckCombos {
    pub included: Vec<Combo>,
    pub almost: Vec<Combo>,
    /// For each missing card of an "almost" combo: whether it is owned.
    pub missing: Vec<ComboCard>,
}

pub async fn deck_combos(state: &AppState, deck: i64) -> Result<DeckCombos> {
    let (cmd, main) = combo_lists(&*lock(state)?, deck)?;
    let Combos { included, almost } = web::find_combos(state, deck, &cmd, &main).await?;
    let conn = lock(state)?;
    let mut missing: Vec<ComboCard> = Vec::new();
    for n in almost.iter().flat_map(|c| c.missing.iter()) {
        if missing.iter().any(|m| &m.name == n) {
            continue;
        }
        let (in_boxes, owned) = match oracle_by_name(&conn, n)? {
            Some(o) => {
                let (b, t, _) = holdings(&conn, &o)?;
                (b, t)
            }
            None => (0, 0),
        };
        missing.push(ComboCard { name: n.clone(), owned, in_boxes });
    }
    Ok(DeckCombos { included, almost, missing })
}

/// Two-card combos of the deck, from the last Commander Spellbook answer for this exact list
/// (None when the deck's combos have not been looked up since its last change).
pub fn two_card_combos(conn: &Connection, deck: i64) -> Result<Option<Vec<String>>> {
    let (cmd, main) = combo_lists(conn, deck)?;
    let print = web::fingerprint(&cmd, &main);
    Ok(web::cached_combos(conn, deck, &print, 30 * 86_400)?.map(|c| {
        c.included.into_iter().filter(|c| c.cards.len() == 2).map(|c| c.cards.join(" + ")).collect()
    }))
}
