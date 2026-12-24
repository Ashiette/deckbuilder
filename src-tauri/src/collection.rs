//! The Collection screen's data: one entry per card, and the detail of one card.
//! Grouping by colour, type and rarity is done by the interface, so its toggles need no new query.

use crate::error::Result;
use crate::scryfall::model::Face;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize)]
pub struct CollectionEntry {
    pub oracle_id: String,
    pub name: String,
    pub mana_cost: Option<String>,
    pub cmc: f64,
    pub type_line: String,
    pub colors: String,
    /// Highest rarity among the printings owned.
    pub rarity: String,
    /// Printing shown as the thumbnail: the one with the most copies.
    pub scryfall_id: String,
    /// Real copies counted (proxies excluded).
    pub qty: i64,
    pub foil: i64,
    pub proxies: i64,
    /// Copies in decks, per deck (only filled when decks are included).
    pub in_decks: Vec<(String, i64)>,
    pub price_eur: Option<f64>,
    /// Rules text (every face), for the search.
    pub oracle_text: String,
    /// Sets of the printings owned: (code, name, release date "YYYY-MM-DD" or empty).
    pub sets: Vec<(String, String, String)>,
    /// Storage boxes holding real copies.
    pub boxes: Vec<String>,
}

fn rarity_rank(r: &str) -> u8 {
    match r {
        "common" => 0,
        "uncommon" => 1,
        "rare" => 2,
        _ => 3, // mythic, special, bonus
    }
}

/// Every card in storage boxes, and in decks too when `include_decks` is true.
/// Basic lands are left out: they are not tracked in the collection.
pub fn collection(conn: &Connection, include_decks: bool) -> Result<Vec<CollectionEntry>> {
    let mut st = conn.prepare(
        "SELECT c.oracle_id, c.name, c.mana_cost, c.cmc, c.type_line, c.colors,
                p.rarity, p.scryfall_id, cp.qty, cp.finish, cp.is_proxy, l.kind, l.name,
                CASE WHEN cp.finish = 'normal' THEN p.price_eur ELSE COALESCE(p.price_eur_foil, p.price_eur) END,
                COALESCE(c.oracle_text, ''), c.faces, p.set_code, p.set_name,
                COALESCE(json_extract(p.raw, '$.released_at'), '')
         FROM copy cp
         JOIN printing p ON p.scryfall_id = cp.scryfall_id
         JOIN card c ON c.oracle_id = p.oracle_id
         JOIN location l ON l.id = cp.location_id
         WHERE c.type_line NOT LIKE 'Basic %' AND (l.kind = 'box' OR ?1)",
    )?;
    let mut map: BTreeMap<String, (CollectionEntry, BTreeMap<String, i64>, BTreeMap<String, i64>)> = BTreeMap::new();
    let rows = st.query_map(params![include_decks], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
            r.get::<_, f64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, i64>(8)?,
            r.get::<_, String>(9)?,
            r.get::<_, bool>(10)?,
            r.get::<_, String>(11)?,
            r.get::<_, String>(12)?,
            r.get::<_, Option<f64>>(13)?,
            r.get::<_, String>(14)?,
            r.get::<_, String>(15)?,
            r.get::<_, String>(16)?,
            r.get::<_, String>(17)?,
            r.get::<_, String>(18)?,
        ))
    })?;
    for row in rows {
        let (oracle, name, mana_cost, cmc, type_line, colors, rarity, sid, qty, finish, proxy, kind, loc, price, text, faces, set, set_name, released) =
            row?;
        let (e, per_printing, decks) = map.entry(oracle.clone()).or_insert_with(|| {
            (
                CollectionEntry {
                    oracle_id: oracle,
                    name,
                    mana_cost,
                    cmc,
                    type_line,
                    colors,
                    rarity: rarity.clone(),
                    scryfall_id: sid.clone(),
                    qty: 0,
                    foil: 0,
                    proxies: 0,
                    in_decks: Vec::new(),
                    price_eur: None,
                    oracle_text: if text.is_empty() {
                        let f: Vec<crate::scryfall::model::Face> = serde_json::from_str(&faces).unwrap_or_default();
                        f.iter().filter_map(|f| f.oracle_text.clone()).collect::<Vec<_>>().join("\n")
                    } else {
                        text
                    },
                    sets: Vec::new(),
                    boxes: Vec::new(),
                },
                BTreeMap::new(),
                BTreeMap::new(),
            )
        });
        if rarity_rank(&rarity) > rarity_rank(&e.rarity) {
            e.rarity = rarity;
        }
        if proxy {
            e.proxies += qty;
            continue;
        }
        e.qty += qty;
        if finish != "normal" {
            e.foil += qty;
        }
        if let Some(p) = price {
            e.price_eur = Some(e.price_eur.map_or(p, |old: f64| old.max(p)));
        }
        *per_printing.entry(sid).or_insert(0) += qty;
        if !e.sets.iter().any(|(c, _, _)| *c == set) {
            e.sets.push((set, set_name, released));
        }
        if kind == "deck" {
            *decks.entry(loc).or_insert(0) += qty;
        } else if !e.boxes.contains(&loc) {
            e.boxes.push(loc);
        }
    }
    Ok(map
        .into_values()
        .map(|(mut e, per_printing, decks)| {
            if let Some((sid, _)) = per_printing.iter().max_by_key(|(_, q)| **q) {
                e.scryfall_id = sid.clone();
            }
            e.in_decks = decks.into_iter().collect();
            e
        })
        // A card held only as proxies is not part of the collection.
        .filter(|e| e.qty > 0)
        .collect())
}

#[derive(Debug, Clone, Serialize)]
pub struct OwnedCopy {
    /// The copy row, for the proxy toggle and moves (a row can hold several identical copies).
    pub copy_id: i64,
    pub location_id: i64,
    pub scryfall_id: String,
    pub set_code: String,
    pub set_name: String,
    pub collector_number: String,
    pub rarity: String,
    pub lang: Option<String>,
    pub finish: String,
    pub qty: i64,
    pub is_proxy: bool,
    pub location_kind: String,
    pub location_name: String,
    pub price_eur: Option<f64>,
    pub has_back: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WantedBy {
    pub deck_id: i64,
    pub name: String,
    pub qty: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CardDetail {
    pub oracle_id: String,
    pub name: String,
    pub mana_cost: Option<String>,
    pub type_line: String,
    pub oracle_text: Option<String>,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub loyalty: Option<String>,
    pub faces: Vec<Face>,
    pub game_changer: bool,
    pub commander_legality: Option<String>,
    /// Colour identity, e.g. "WB" ("" = colourless): which decks it can join.
    pub color_identity: String,
    pub copies: Vec<OwnedCopy>,
    /// Decks whose list asks for this card, with the quantity asked.
    pub wanted_by: Vec<WantedBy>,
    /// Flavour text of the printing shown (an owned copy's, else any), faces joined.
    pub flavor_text: Option<String>,
    /// A battle's defence.
    pub defense: Option<String>,
    /// Every printing known to the app with its prices (Scryfall's, from Cardmarket), cheapest first.
    pub prices: Vec<PrintingPrice>,
    /// It can lead a Commander deck (Collection's "Build a deck with it as commander").
    pub can_lead: bool,
    /// Its French name, type line and rules text, when the interface is in French and they are known.
    pub french: Option<crate::french::French>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PrintingPrice {
    pub scryfall_id: String,
    pub set_code: String,
    pub set_name: String,
    pub eur: Option<f64>,
    pub eur_foil: Option<f64>,
    /// This printing's Cardmarket page (Scryfall's link, tracking removed), else a search by name.
    pub cardmarket_url: String,
}

/// Flavour text and defence from a printing's Scryfall JSON (top level, else the faces).
fn printing_extras(conn: &Connection, oracle_id: &str, owned: Option<&str>) -> Result<(Option<String>, Option<String>)> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT raw FROM printing WHERE oracle_id = ?1 ORDER BY scryfall_id IS ?2 DESC, lang = 'en' DESC LIMIT 1",
            params![oracle_id, owned],
            |r| r.get(0),
        )
        .optional()?;
    let Some(v) = raw.and_then(|r| serde_json::from_str::<serde_json::Value>(&r).ok()) else { return Ok((None, None)) };
    let pick = |key: &str| -> Option<String> {
        if let Some(t) = v.get(key).and_then(|t| t.as_str()) {
            return Some(t.to_string());
        }
        let faces: Vec<String> = v
            .get("card_faces")
            .and_then(|f| f.as_array())
            .map(|f| f.iter().filter_map(|f| f.get(key).and_then(|t| t.as_str()).map(String::from)).collect())
            .unwrap_or_default();
        (!faces.is_empty()).then(|| faces.join("\n\n"))
    };
    Ok((pick("flavor_text"), pick("defense")))
}

/// Makes sure a card is stored: an opponent's commander is often known only by the offline commander list
/// (name, colours, art). Fetched from Scryfall by the printing given, else (none given, or an id Scryfall
/// has since replaced) by the card itself.
pub async fn ensure_card(state: &crate::AppState, oracle_id: &str, scryfall_id: Option<&str>) -> Result<()> {
    let db = || state.db.lock().map_err(|_| crate::error::Error::Other("database lock".into()));
    let known = || -> Result<bool> { Ok(db()?.query_row("SELECT EXISTS (SELECT 1 FROM card WHERE oracle_id = ?1)", [oracle_id], |r| r.get(0))?) };
    if known()? {
        return Ok(());
    }
    if let Some(id) = scryfall_id {
        let found = state.scryfall.collection(&[crate::scryfall::Identifier::Id { id: id.to_string() }]).await?;
        crate::db::store_cards(&mut *db()?, &found.cards)?;
        if known()? {
            return Ok(());
        }
    }
    let prints = state.scryfall.prints_of(oracle_id).await?;
    crate::db::store_cards(&mut *db()?, &prints)?;
    if known()? {
        return Ok(());
    }
    Err(crate::error::Error::Other(crate::i18n::tr("Scryfall doesn't know this card", "Scryfall ne connaît pas cette carte").into()))
}

pub fn card_detail(conn: &Connection, oracle_id: &str) -> Result<CardDetail> {
    let mut d = conn.query_row(
        "SELECT oracle_id, name, mana_cost, type_line, oracle_text, power, toughness, loyalty, faces,
                game_changer, commander_legality, color_identity
         FROM card WHERE oracle_id = ?1",
        [oracle_id],
        |r| {
            let faces: String = r.get(8)?;
            Ok(CardDetail {
                oracle_id: r.get(0)?,
                name: r.get(1)?,
                mana_cost: r.get(2)?,
                type_line: r.get(3)?,
                oracle_text: r.get(4)?,
                power: r.get(5)?,
                toughness: r.get(6)?,
                loyalty: r.get(7)?,
                faces: serde_json::from_str(&faces).unwrap_or_default(),
                game_changer: r.get(9)?,
                commander_legality: r.get(10)?,
                color_identity: r.get(11)?,
                copies: Vec::new(),
                wanted_by: Vec::new(),
                flavor_text: None,
                defense: None,
                prices: Vec::new(),
                can_lead: false,
                french: None,
            })
        },
    )?;
    // Same test as Build's commander list (oracle text and the faces' JSON, as there).
    let faces_text: String = conn.query_row("SELECT faces FROM card WHERE oracle_id = ?1", [oracle_id], |r| r.get(0))?;
    let text = format!("{} {}", d.oracle_text.as_deref().unwrap_or(""), faces_text);
    d.can_lead = crate::tags::Tags::load(conn)?.can_lead(oracle_id, &d.type_line, &text);
    let mut st = conn.prepare(
        "SELECT p.scryfall_id, p.set_code, p.set_name, p.collector_number, p.rarity, cp.lang, cp.finish,
                cp.qty, cp.is_proxy, l.kind, l.name,
                CASE WHEN cp.finish = 'normal' THEN p.price_eur ELSE COALESCE(p.price_eur_foil, p.price_eur) END,
                p.back_small IS NOT NULL, cp.id, l.id
         FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
         WHERE p.oracle_id = ?1
         ORDER BY l.kind, l.name COLLATE NOCASE, p.set_code, cp.is_proxy",
    )?;
    d.copies = st
        .query_map([oracle_id], |r| {
            Ok(OwnedCopy {
                copy_id: r.get(13)?,
                location_id: r.get(14)?,
                scryfall_id: r.get(0)?,
                set_code: r.get(1)?,
                set_name: r.get(2)?,
                collector_number: r.get(3)?,
                rarity: r.get(4)?,
                lang: r.get(5)?,
                finish: r.get(6)?,
                qty: r.get(7)?,
                is_proxy: r.get(8)?,
                location_kind: r.get(9)?,
                location_name: r.get(10)?,
                price_eur: r.get(11)?,
                has_back: r.get(12)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut st = conn.prepare(
        "SELECT l.id, l.name, SUM(s.qty) FROM deck_slot s JOIN location l ON l.id = s.deck_id
         WHERE s.oracle_id = ?1 GROUP BY l.id ORDER BY l.name COLLATE NOCASE",
    )?;
    d.wanted_by = st
        .query_map([oracle_id], |r| Ok(WantedBy { deck_id: r.get(0)?, name: r.get(1)?, qty: r.get(2)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let owned = d.copies.iter().find(|c| !c.is_proxy).or(d.copies.first()).map(|c| c.scryfall_id.clone());
    (d.flavor_text, d.defense) = printing_extras(conn, oracle_id, owned.as_deref())?;
    let mut st = conn.prepare(
        "SELECT scryfall_id, set_code, set_name, price_eur, price_eur_foil, json_extract(raw, '$.purchase_uris.cardmarket')
         FROM printing WHERE oracle_id = ?1
         ORDER BY price_eur IS NULL, price_eur, set_code",
    )?;
    let name = d.name.clone();
    d.prices = st
        .query_map([oracle_id], |r| {
            let link: Option<String> = r.get(5)?;
            Ok(PrintingPrice {
                scryfall_id: r.get(0)?,
                set_code: r.get(1)?,
                set_name: r.get(2)?,
                eur: r.get(3)?,
                eur_foil: r.get(4)?,
                cardmarket_url: link
                    .map(|l| crate::wishlist::clean_link(&l))
                    .unwrap_or_else(|| crate::wishlist::search_url(&name)),
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    if crate::i18n::french() {
        d.french = crate::french::of(conn, oracle_id)?;
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::import::{CsvRow, DeckLine, Board};
    use crate::library;

    fn add(conn: &Connection, oracle: &str, name: &str, type_line: &str, colors: &str, printing: &str, rarity: &str) {
        conn.execute(
            "INSERT OR IGNORE INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity,
                produced_mana, keywords, game_changer, faces, tokens, updated_at)
             VALUES (?1, ?2, 'normal', 3, ?3, ?4, ?4, '', '[]', 0, '[]', '[]', 0)",
            params![oracle, name, type_line, colors],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang,
                price_eur, raw, updated_at)
             VALUES (?1, ?2, 'SET', 'Set', '1', ?3, 'en', 1.5, '{}', 0)",
            params![printing, oracle, rarity],
        )
        .unwrap();
    }

    fn row(id: &str, qty: i64, finish: &str) -> CsvRow {
        CsvRow {
            line: 0,
            name: String::new(),
            scryfall_id: id.into(),
            qty,
            finish: finish.into(),
            condition: None,
            lang: Some("en".into()),
            is_proxy: false,
            purchase_price: None,
            added_at: None,
        }
    }

    #[test]
    fn flavour_text_and_defence() {
        let conn = db::open_in_memory().unwrap();
        add(&conn, "o1", "Invasion of Tarkir", "Battle — Siege", "R", "p1", "uncommon");
        conn.execute(
            "UPDATE printing SET raw = ?1 WHERE scryfall_id = 'p1'",
            [r#"{"card_faces":[{"defense":"5"},{"flavor_text":"Dragons rise."}]}"#],
        )
        .unwrap();
        let d = card_detail(&conn, "o1").unwrap();
        assert_eq!((d.defense.as_deref(), d.flavor_text.as_deref()), (Some("5"), Some("Dragons rise.")));
        add(&conn, "o2", "Sol Ring", "Artifact", "", "p2", "uncommon");
        conn.execute("UPDATE printing SET raw = ?1 WHERE scryfall_id = 'p2'", [r#"{"flavor_text":"Ring."}"#]).unwrap();
        let d = card_detail(&conn, "o2").unwrap();
        assert_eq!((d.defense, d.flavor_text.as_deref()), (None, Some("Ring.")));
    }

    #[test]
    fn entries_merge_printings_and_keep_highest_rarity() {
        let mut conn = db::open_in_memory().unwrap();
        add(&conn, "o-abrade", "Abrade", "Instant", "R", "p-abrade-soc", "uncommon");
        add(&conn, "o-abrade", "Abrade", "Instant", "R", "p-abrade-inr", "common");
        add(&conn, "o-mountain", "Mountain", "Basic Land — Mountain", "", "p-mountain", "common");
        add(&conn, "o-sheo", "Sheoldred", "Legendary Creature", "B", "p-sheo", "rare");
        library::replace_box(
            &mut conn,
            "Red",
            &[row("p-abrade-soc", 1, "normal"), row("p-abrade-inr", 2, "foil"), row("p-mountain", 20, "normal")],
        )
        .unwrap();
        let line = DeckLine {
            line: 1,
            qty: 1,
            name: "Sheoldred".into(),
            set: None,
            collector_number: None,
            finish: "normal".into(),
            board: Board::Main,
        };
        library::replace_deck(&mut conn, "Rata", &[(line, "p-sheo".into())]).unwrap();

        let boxes_only = collection(&conn, false).unwrap();
        assert_eq!(boxes_only.len(), 1, "Mountain left out, Sheoldred is only in a deck");
        let a = &boxes_only[0];
        assert_eq!((a.qty, a.foil, a.rarity.as_str()), (3, 2, "uncommon"));
        assert_eq!(a.scryfall_id, "p-abrade-inr", "thumbnail = printing with most copies");

        let all = collection(&conn, true).unwrap();
        let s = all.iter().find(|e| e.name == "Sheoldred").unwrap();
        assert_eq!(s.in_decks, vec![("Rata".to_string(), 1)]);

        let d = card_detail(&conn, "o-sheo").unwrap();
        assert_eq!(d.copies.len(), 1);
        assert_eq!((d.wanted_by[0].name.as_str(), d.wanted_by[0].qty), ("Rata", 1));
    }
}
