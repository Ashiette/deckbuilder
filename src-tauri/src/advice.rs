//! Deck-building help: EDHREC's suggestions for a commander, matched against the collection
//! (owned or not, where the copies are, already in the deck), with each card's roles; and the
//! combos Commander Spellbook finds in a deck.

use crate::i18n::{tr};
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

#[derive(Debug, Clone, Default, Serialize)]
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
    /// Cheapest euro price among the known printings (Scryfall's, from Cardmarket).
    pub price_eur: Option<f64>,
}

fn cheapest(conn: &Connection, oracle: &str) -> Result<Option<f64>> {
    Ok(conn.query_row("SELECT MIN(price_eur) FROM printing WHERE oracle_id = ?1", [oracle], |r| r.get(0))?)
}

#[derive(Debug, Clone, Serialize)]
pub struct Market {
    pub oracle_id: String,
    /// Real copies owned anywhere.
    pub owned: i64,
    /// Cheapest known printing, in euros.
    pub price_eur: Option<f64>,
}

/// For a list of cards (the Build tab's picks): what is owned and what buying one costs, as of now.
pub fn market(conn: &Connection, oracles: &[String]) -> Result<Vec<Market>> {
    oracles
        .iter()
        .map(|o| {
            let (_, owned, _) = holdings(conn, o)?;
            Ok(Market { oracle_id: o.clone(), owned, price_eur: cheapest(conn, o)? })
        })
        .collect()
}

/// A card shaped as a suggestion without EDHREC numbers, filed under its front face's type.
fn plain_suggestion(conn: &Connection, tags: &Tags, oracle: String, name: String, type_line: String, cmc: f64, sid: String) -> Result<Suggestion> {
    let (in_boxes, owned, in_decks) = holdings(conn, &oracle)?;
    let section = section_of(&type_line).into();
    Ok(Suggestion {
        roles: roles(tags, &oracle),
        price_eur: cheapest(conn, &oracle)?,
        name,
        oracle_id: Some(oracle),
        scryfall_id: Some(sid),
        type_line,
        cmc,
        section,
        inclusion: 0.0,
        synergy: 0.0,
        top: false,
        in_deck: false,
        owned,
        in_boxes,
        in_decks,
    })
}

/// Cards matching a search (Scryfall's syntax, or just words of the name) that fit a colour identity
/// and are allowed in Commander: Scryfall's first page (175 at most, most played on EDHREC first),
/// stored, shaped like suggestions. Basic lands left out.
/// Cards for the collection's "+ Add cards", any colour (basic lands are not tracked): from the
/// database first (every word in the name, the cards you own first), or from Scryfall with
/// `online`. Each comes with a printing to record: the one you own most, else an English one, the newest.
pub async fn find_cards(state: &AppState, query: &str, online: bool) -> Result<Vec<Suggestion>> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let found: Vec<String> = if online {
        let r = state.scryfall.search(&format!("({query}) -t:basic")).await?;
        let mut conn = lock(state)?;
        db::store_cards(&mut conn, &r.cards)?;
        let mut v = Vec::new();
        for (card, _) in &r.cards {
            if let Some(o) = oracle_by_name(&conn, &card.name)? {
                if !v.contains(&o) {
                    v.push(o);
                }
            }
        }
        v
    } else {
        let conn = lock(state)?;
        find_local(&conn, &words)?
    };
    let conn = lock(state)?;
    let tags = Tags::load(&conn)?;
    let mut out = Vec::new();
    for oracle in found {
        let (name, type_line, cmc): (String, String, f64) =
            conn.query_row("SELECT name, type_line, cmc FROM card WHERE oracle_id = ?1", [&oracle], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let sid: Option<String> = conn
            .query_row(
                "SELECT p.scryfall_id FROM printing p WHERE p.oracle_id = ?1
                 ORDER BY (SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp WHERE cp.scryfall_id = p.scryfall_id AND NOT cp.is_proxy) DESC,
                          p.lang = 'en' DESC, json_extract(p.raw, '$.released_at') DESC
                 LIMIT 1",
                [&oracle],
                |r| r.get(0),
            )
            .optional()?;
        let Some(sid) = sid else { continue };
        out.push(plain_suggestion(&conn, &tags, oracle, name, type_line, cmc, sid)?);
    }
    Ok(out)
}

/// The database's cards whose name holds every word (lower case), the owned ones first, then those
/// starting with the words; basic lands left out.
fn find_local(conn: &Connection, words: &[String]) -> Result<Vec<String>> {
    let like = words.iter().map(|_| "lower(c.name) LIKE ?").collect::<Vec<_>>().join(" AND ");
    let sql = format!(
        "SELECT c.oracle_id FROM card c WHERE {like} AND c.type_line NOT LIKE 'Basic %'
         ORDER BY EXISTS (SELECT 1 FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                          WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy) DESC,
                  lower(c.name) LIKE ?{} DESC, c.name
         LIMIT 40",
        words.len() + 1
    );
    let mut args: Vec<String> = words.iter().map(|w| format!("%{w}%")).collect();
    args.push(format!("{}%", words.join(" ")));
    let v: Vec<String> = conn
        .prepare(&sql)?
        .query_map(rusqlite::params_from_iter(args.iter()), |r| r.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(v)
}

pub async fn search_cards(state: &AppState, query: &str, identity: &str) -> Result<Vec<Suggestion>> {
    let ci = if identity.is_empty() { "c" } else { identity };
    let q = format!("({query}) id<={ci} legal:commander -t:basic");
    let found = state.scryfall.search(&q).await?;
    let mut conn = lock(state)?;
    db::store_cards(&mut conn, &found.cards)?;
    let tags = Tags::load(&conn)?;
    let mut out = Vec::new();
    for (card, _) in &found.cards {
        let Some(oracle) = oracle_by_name(&conn, &card.name)? else { continue };
        let (name, type_line, cmc): (String, String, f64) =
            conn.query_row("SELECT name, type_line, cmc FROM card WHERE oracle_id = ?1", [&oracle], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        out.push(plain_suggestion(&conn, &tags, oracle, name, type_line, cmc, card.id.clone())?);
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize)]
pub struct Suggestions {
    pub commanders: Vec<String>,
    pub num_decks: i64,
    pub url: String,
    /// The commander's EDHREC themes, and decks per bracket and budget (for the EDHREC choices).
    pub themes: Vec<web::Theme>,
    pub brackets: std::collections::BTreeMap<String, i64>,
    pub budgets: std::collections::BTreeMap<String, i64>,
    pub cards: Vec<Suggestion>,
    /// False until the role lists have been downloaded.
    pub roles_known: bool,
    /// The deck's current tally (when suggestions are for a deck).
    pub tally: Option<Tally>,
    /// The EDHREC page used (a deck's bracket and theme, or a broader page when EDHREC has none).
    pub filter: web::EdhrecFilter,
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

/// Fills a suggestion with what this device knows of the card: name, type, the printing to show (one
/// owned, else `prefer`, else any), where the copies are, roles and price, and whether `deck` lists it.
fn describe(conn: &Connection, tags: &Tags, s: &mut Suggestion, o: &str, prefer: Option<&str>, deck: Option<i64>) -> Result<()> {
    let (name, type_line, cmc): (String, String, f64) =
        conn.query_row("SELECT name, type_line, cmc FROM card WHERE oracle_id = ?1", [o], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    s.name = name;
    s.type_line = type_line;
    s.cmc = cmc;
    s.scryfall_id = conn
        .query_row(
            "SELECT p.scryfall_id FROM printing p LEFT JOIN copy cp ON cp.scryfall_id = p.scryfall_id
             WHERE p.oracle_id = ?1
             ORDER BY cp.id IS NULL, p.scryfall_id = ?2 DESC, p.lang = 'en' DESC LIMIT 1",
            params![o, prefer],
            |r| r.get(0),
        )
        .optional()?;
    let (boxes, total, decks) = holdings(conn, o)?;
    s.in_boxes = boxes;
    s.owned = total;
    s.in_decks = decks;
    s.roles = roles(tags, o);
    s.price_eur = cheapest(conn, o)?;
    if let Some(d) = deck {
        s.in_deck = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board <> 'maybe')",
            params![d, o],
            |r| r.get(0),
        )?;
    }
    s.oracle_id = Some(o.to_string());
    Ok(())
}

/// A whole decklist checked against the collection (Build › + Decklist): its cards as suggestions,
/// basic lands apart, and the names Scryfall does not know.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Decklist {
    pub cards: Vec<Suggestion>,
    pub basics: Vec<(String, i64)>,
    pub unknown: Vec<String>,
}

const BASICS: [&str; 6] = ["Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"];

pub async fn decklist(state: &AppState, entries: &[(String, i64)]) -> Result<Decklist> {
    let mut out = Decklist::default();
    let mut names: Vec<String> = Vec::new();
    for (n, q) in entries {
        let front = n.split(" // ").next().unwrap_or(n).trim();
        if let Some(b) = BASICS.iter().find(|b| front.eq_ignore_ascii_case(b) || front.eq_ignore_ascii_case(&format!("Snow-Covered {b}"))) {
            match out.basics.iter_mut().find(|(x, _)| x == b) {
                Some((_, n)) => *n += q,
                None => out.basics.push((b.to_string(), *q)),
            }
        } else if !names.iter().any(|x| x.eq_ignore_ascii_case(n)) {
            names.push(n.clone());
        }
    }
    let unknown: Vec<Identifier> = {
        let conn = lock(state)?;
        let mut v = Vec::new();
        for n in &names {
            if oracle_by_name(&conn, n)?.is_none() {
                v.push(Identifier::Name { name: n.clone() });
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
    for n in names {
        let Some(o) = oracle_by_name(&conn, &n)? else {
            out.unknown.push(n);
            continue;
        };
        let mut s = Suggestion { name: n, section: String::new(), ..Default::default() };
        describe(&conn, &tags, &mut s, &o, None, None)?;
        s.section = section_of(&s.type_line).into();
        out.cards.push(s);
    }
    Ok(out)
}

/// One entry per card, in EDHREC's order: (section, card, also in a summary section).
/// A card is listed under its type section; one that EDHREC lists only in a summary section
/// ("Top Cards", "New Cards"…) stays under that section's own name, where EDHREC shows it.
fn edhrec_order(sections: &[web::EdhrecSection]) -> Vec<(String, web::EdhrecCard, bool)> {
    let summary = |h: &str| SUMMARY_SECTIONS.contains(&h);
    let typed: std::collections::HashSet<&str> =
        sections.iter().filter(|s| !summary(&s.header)).flat_map(|s| s.cards.iter().map(|c| c.name.as_str())).collect();
    let in_summary: std::collections::HashSet<&str> =
        sections.iter().filter(|s| summary(&s.header)).flat_map(|s| s.cards.iter().map(|c| c.name.as_str())).collect();
    let mut order = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for s in sections {
        let sum = summary(&s.header);
        for c in &s.cards {
            if (sum && typed.contains(c.name.as_str())) || !seen.insert(c.name.clone()) {
                continue;
            }
            order.push((s.header.clone(), c.clone(), in_summary.contains(c.name.as_str())));
        }
    }
    order
}

/// Sections without EDHREC's order (cards owned): EDHREC's usual order of the type sections.
fn section_rank(section: &str) -> usize {
    ["Creatures", "Instants", "Sorceries", "Artifacts", "Enchantments", "Planeswalkers", "Battles", "Lands"]
        .iter()
        .position(|s| *s == section)
        .unwrap_or(8)
}

/// EDHREC's type section for a type line ("Creatures", "Instants", … "Lands").
fn section_of(type_line: &str) -> &'static str {
    let t = type_line.split(" // ").next().unwrap_or(type_line);
    for (w, s) in [("Creature", "Creatures"), ("Land", "Lands"), ("Planeswalker", "Planeswalkers"), ("Battle", "Battles"), ("Instant", "Instants"), ("Sorcery", "Sorceries"), ("Artifact", "Artifacts"), ("Enchantment", "Enchantments")] {
        if t.contains(w) {
            return s;
        }
    }
    "Other"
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
pub async fn suggestions(state: &AppState, commanders: &[String], deck: Option<i64>, filter: &web::EdhrecFilter) -> Result<Suggestions> {
    let page = web::edhrec_page(state, commanders, filter).await?;

    let order = edhrec_order(&page.sections);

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
            price_eur: None,
            oracle_id: None,
        };
        if let Some(o) = &oracle {
            describe(&conn, &tags, &mut s, o, c.id.as_deref(), deck)?;
        }
        s.oracle_id = oracle;
        cards.push(s);
    }
    Ok(Suggestions {
        commanders: commanders.to_vec(),
        num_decks: page.num_decks,
        url: format!("{}{}", page.url, filter.path()),
        themes: page.themes,
        brackets: page.brackets,
        budgets: page.budgets,
        cards,
        roles_known: tags::ROLES.iter().all(|r| tags.known(r)),
        filter: filter.clone(),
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
    /// None when Scryfall could not be reached and the card is not in the database yet.
    pub oracle_id: Option<String>,
    pub owned: i64,
    pub in_boxes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeckCombos {
    pub included: Vec<Combo>,
    pub almost: Vec<Combo>,
    /// For each missing card of an "almost" combo: whether it is owned.
    pub missing: Vec<ComboCard>,
    /// A printing to show for each card of the combos (from the database, else fetched from
    /// Scryfall once and kept), so a card you do not own still has its picture.
    pub pictures: HashMap<String, String>,
}

pub async fn deck_combos(state: &AppState, deck: i64) -> Result<DeckCombos> {
    let (cmd, main) = combo_lists(&*lock(state)?, deck)?;
    let Combos { included, almost } = web::find_combos(state, deck, &cmd, &main).await?;
    // Pictures: the database first, then Scryfall (kept), so they are fetched once.
    let mut names: Vec<String> = Vec::new();
    for n in included.iter().chain(&almost).flat_map(|c| c.cards.iter()) {
        if !names.contains(n) {
            names.push(n.clone());
        }
    }
    let wants: Vec<crate::resolve::Want> = names.iter().map(|n| crate::resolve::Want::Name(n.clone())).collect();
    let ids = match crate::resolve::resolve(state, &wants).await {
        Ok(ids) => ids,
        // Offline: what the database already knows.
        Err(_) => {
            let conn = lock(state)?;
            names.iter().map(|n| crate::library::printing_by_name(&conn, n).ok().flatten()).collect()
        }
    };
    let pictures = names.into_iter().zip(ids).filter_map(|(n, id)| Some((n, id?))).collect();
    // Missing cards, after the pictures so a card fetched from Scryfall has its oracle id.
    let mut missing: Vec<ComboCard> = Vec::new();
    {
        let conn = lock(state)?;
        for n in almost.iter().flat_map(|c| c.missing.iter()) {
            if missing.iter().any(|m| &m.name == n) {
                continue;
            }
            let oracle_id = oracle_by_name(&conn, n)?;
            let (in_boxes, owned) = match &oracle_id {
                Some(o) => {
                    let (b, t, _) = holdings(&conn, o)?;
                    (b, t)
                }
                None => (0, 0),
            };
            missing.push(ComboCard { name: n.clone(), oracle_id, owned, in_boxes });
        }
    }
    Ok(DeckCombos { included, almost, missing, pictures })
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

// ---------- Build tab: a new deck from a commander Warren owns ----------

#[derive(Debug, Clone, Serialize)]
pub struct Candidate {
    pub oracle_id: String,
    pub name: String,
    pub scryfall_id: String,
    pub color_identity: String,
    pub type_line: String,
    /// Decks this card already leads.
    pub leads: Vec<String>,
    pub in_boxes: i64,
    /// Scryfall's EDHREC popularity rank (1 = the most played card), when known.
    pub edhrec_rank: Option<i64>,
    /// The newest copy's id (copies are numbered as they are added), for "Recently added".
    pub added_at: i64,
}

/// Cards owned (real copies) that can lead a deck (`Tags::can_lead`).
pub fn commander_candidates(conn: &Connection) -> Result<Vec<Candidate>> {
    candidates(conn, None)
}

/// One commander, owned or not (Build › All commanders), once its card is stored.
pub fn commander_candidate(conn: &Connection, oracle_id: &str) -> Result<Option<Candidate>> {
    Ok(candidates(conn, Some(oracle_id))?.into_iter().next())
}

/// `only`: that card, owned or not (its picture: an owned copy's, else the printing kept); none:
/// every owned card that can lead a deck.
fn candidates(conn: &Connection, only: Option<&str>) -> Result<Vec<Candidate>> {
    let tags = Tags::load(conn)?;
    let which = if only.is_some() {
        "c.oracle_id = ?1"
    } else {
        "?1 IS NULL AND EXISTS (SELECT 1 FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                       WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy)"
    };
    let mut st = conn.prepare(&format!(
        "SELECT c.oracle_id, c.name, c.color_identity, c.type_line || char(10) || COALESCE(c.oracle_text, '') || ' ' || c.faces,
                COALESCE((SELECT cp.scryfall_id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy ORDER BY cp.id LIMIT 1),
                 (SELECT p.scryfall_id FROM printing p WHERE p.oracle_id = c.oracle_id LIMIT 1)),
                (SELECT MIN(json_extract(p.raw, '$.edhrec_rank')) FROM printing p WHERE p.oracle_id = c.oracle_id),
                (SELECT MAX(cp.id) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id WHERE p.oracle_id = c.oracle_id)
         FROM card c
         WHERE {which}
         ORDER BY c.name"
    ))?;
    let rows = st
        .query_map([only], |r| {
            Ok((
                (r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, String>(4)?),
                (r.get::<_, Option<i64>>(5)?, r.get::<_, Option<i64>>(6)?),
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for ((oracle, name, identity, type_and_text, sid), (edhrec_rank, added_at)) in rows {
        let (type_line, text) = type_and_text.split_once('\n').unwrap_or((&type_and_text, ""));
        let type_line = type_line.to_string();
        if only.is_none() && !tags.can_lead(&oracle, &type_line, text) {
            continue;
        }
        let leads: Vec<String> = conn
            .prepare(
                "SELECT l.name FROM deck_slot s JOIN location l ON l.id = s.deck_id
                 WHERE s.oracle_id = ?1 AND s.board = 'commander' ORDER BY l.name",
            )?
            .query_map([&oracle], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let (in_boxes, _, _) = holdings(conn, &oracle)?;
        out.push(Candidate {
            oracle_id: oracle,
            name,
            scryfall_id: sid,
            color_identity: identity,
            type_line,
            leads,
            in_boxes,
            edhrec_rank,
            added_at: added_at.unwrap_or(0),
        });
    }
    Ok(out)
}

/// Everything owned (real copies) that fits a colour identity and is allowed in Commander,
/// basic lands left out, shaped like suggestions (no EDHREC numbers).
pub fn owned_in_identity(conn: &Connection, identity: &str) -> Result<Vec<Suggestion>> {
    let tags = Tags::load(conn)?;
    let mut st = conn.prepare(
        "SELECT c.oracle_id, c.name, c.type_line, c.cmc, c.color_identity,
                (SELECT cp.scryfall_id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy ORDER BY cp.id LIMIT 1)
         FROM card c
         WHERE c.type_line NOT LIKE 'Basic %' AND COALESCE(c.commander_legality, 'legal') = 'legal'
           AND EXISTS (SELECT 1 FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                       WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy)
         ORDER BY c.name",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for (oracle, name, type_line, cmc, ci, sid) in rows {
        if !ci.chars().all(|c| identity.contains(c)) {
            continue;
        }
        out.push(plain_suggestion(conn, &tags, oracle, name, type_line, cmc, sid)?);
    }
    // By type section (stable: by name inside each).
    out.sort_by_key(|s| section_rank(&s.section));
    Ok(out)
}

/// Creates a new deck as a plan (list only, no copies moved): the commanders, the picked cards,
/// and basic lands by name. Returns the deck's id. Fails if a deck of that name exists.
pub async fn create_deck(
    state: &AppState,
    name: &str,
    commanders: &[String],
    cards: &[String],
    basics: &[(String, i64)],
) -> Result<i64> {
    use crate::import::{Board, DeckLine};
    let name = crate::library::clean_name(name)?;
    // Basic lands may never have been seen on this device.
    let missing: Vec<Identifier> = {
        let conn = lock(state)?;
        let mut v = Vec::new();
        for (b, _) in basics {
            if crate::library::printing_by_name(&conn, b)?.is_none() {
                v.push(Identifier::Name { name: b.clone() });
            }
        }
        v
    };
    if !missing.is_empty() {
        let lookup = state.scryfall.collection(&missing).await?;
        db::store_cards(&mut *lock(state)?, &lookup.cards)?;
    }
    let mut conn = lock(state)?;
    if crate::library::location_id(&conn, "deck", &name)?.is_some() {
        return Err(Error::Other(if crate::i18n::french() { format!("un deck nommé « {name} » existe déjà") } else { format!("a deck named “{name}” already exists") }));
    }
    let printing = |conn: &Connection, oracle: &str| -> Result<String> {
        conn.query_row(
            "SELECT p.scryfall_id FROM printing p LEFT JOIN copy cp ON cp.scryfall_id = p.scryfall_id AND NOT cp.is_proxy
             WHERE p.oracle_id = ?1 ORDER BY cp.id IS NULL, p.lang = 'en' DESC, p.rowid LIMIT 1",
            [oracle],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::Other(tr("a picked card is unknown on this device", "une carte choisie est inconnue sur cet appareil").into()))
    };
    let line = |n: usize, qty: i64, board: Board| DeckLine {
        line: n,
        qty,
        name: String::new(),
        set: None,
        collector_number: None,
        finish: "normal".into(),
        board,
    };
    let mut lines = Vec::new();
    for o in commanders {
        lines.push((line(lines.len() + 1, 1, Board::Commander), printing(&conn, o)?));
    }
    for o in cards.iter().filter(|o| !commanders.contains(o)) {
        lines.push((line(lines.len() + 1, 1, Board::Main), printing(&conn, o)?));
    }
    for (b, qty) in basics.iter().filter(|(_, q)| *q > 0) {
        let id = crate::library::printing_by_name(&conn, b)?.ok_or_else(|| Error::Other(format!("{b} {}", tr("not found", "introuvable"))))?;
        lines.push((line(lines.len() + 1, *qty, Board::Main), id));
    }
    crate::library::replace_deck_with(&mut conn, &name, &lines, false)
}

#[cfg(test)]
mod order_tests {
    use super::*;
    fn sec(h: &str, names: &[&str]) -> web::EdhrecSection {
        web::EdhrecSection {
            header: h.into(),
            cards: names.iter().map(|n| web::EdhrecCard { name: n.to_string(), id: None, num_decks: 1, potential_decks: 2, synergy: 0.0 }).collect(),
        }
    }

    #[test]
    fn edhrec_order_keeps_the_page_order() {
        let page = [
            sec("New Cards", &["Fresh", "Bear"]),
            sec("Top Cards", &["Swords", "Bear"]),
            sec("Creatures", &["Bear", "Elf"]),
            sec("Instants", &["Bolt", "Elf"]),
        ];
        let got: Vec<(String, String, bool)> = edhrec_order(&page).into_iter().map(|(s, c, t)| (s, c.name, t)).collect();
        let want = [("New Cards", "Fresh", true), ("Top Cards", "Swords", true), ("Creatures", "Bear", true), ("Creatures", "Elf", false), ("Instants", "Bolt", false)];
        assert_eq!(got, want.map(|(s, n, t)| (s.to_string(), n.to_string(), t)));
    }

    #[test]
    fn sections_of_type_lines() {
        assert_eq!(section_of("Sorcery"), "Sorceries");
        assert_eq!(section_of("Artifact Creature — Golem"), "Creatures");
        assert!(section_rank("Creatures") < section_rank("Lands") && section_rank("Lands") < section_rank("Other"));
    }
}

#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn local_search_owned_first() {
        let conn = db::open_in_memory().unwrap();
        for (o, name, t) in [("a", "Sol Ring", "Artifact"), ("b", "Solemn Simulacrum", "Artifact Creature — Golem"), ("c", "Ring of Xathrid", "Artifact"), ("d", "Swamp", "Basic Land — Swamp")] {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana, keywords, game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 1, ?3, '', '', '', '[]', 0, '[]', '[]', 0)",
                params![o, name, t],
            )
            .unwrap();
        }
        let w = |q: &str| q.split_whitespace().map(|x| x.to_lowercase()).collect::<Vec<_>>();
        assert_eq!(find_local(&conn, &w("sol")).unwrap(), vec!["a".to_string(), "b".to_string()]);
        assert_eq!(find_local(&conn, &w("ring")).unwrap(), vec!["c".to_string(), "a".to_string()], "starting with the words first");
        assert!(find_local(&conn, &w("swamp")).unwrap().is_empty(), "basic lands are not tracked");
    }
}
