//! Search everywhere (the app bar's search, Ctrl K on the PC): cards the app knows (owned first),
//! decks (by name or commander), storage boxes and opponents' profiles. Accents and case are ignored
//! only as far as SQLite's LIKE does (ASCII case).

use crate::error::Result;
use rusqlite::{params, Connection};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CardHit {
    pub oracle_id: String,
    pub name: String,
    pub type_line: String,
    pub scryfall_id: Option<String>,
    /// Real copies owned.
    pub owned: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlaceHit {
    pub id: i64,
    pub name: String,
    /// Decks: the commander (art), when there is one.
    pub commander: Option<String>,
    pub scryfall_id: Option<String>,
    pub cards: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileHit {
    pub id: i64,
    pub name: String,
    pub is_me: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct SearchResults {
    pub cards: Vec<CardHit>,
    pub decks: Vec<PlaceHit>,
    pub boxes: Vec<PlaceHit>,
    pub profiles: Vec<ProfileHit>,
}

/// `%word%` for LIKE, with LIKE's own wildcards escaped.
fn pattern(q: &str) -> String {
    let esc = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
    format!("%{esc}%")
}

pub fn search(conn: &Connection, query: &str) -> Result<SearchResults> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(SearchResults::default());
    }
    let like = pattern(q);
    let starts = format!("{}%", &like[1..]);

    let cards = conn
        .prepare(
            "SELECT c.oracle_id, c.name, c.type_line,
                    (SELECT cp.scryfall_id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                     WHERE p.oracle_id = c.oracle_id ORDER BY cp.is_proxy, cp.id LIMIT 1),
                    (SELECT scryfall_id FROM printing WHERE oracle_id = c.oracle_id ORDER BY lang = 'en' DESC LIMIT 1),
                    (SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                     WHERE p.oracle_id = c.oracle_id AND NOT cp.is_proxy) AS owned,
                    (SELECT type_line FROM card_fr WHERE oracle_id = c.oracle_id)
             FROM card c
             WHERE (c.name LIKE ?1 ESCAPE '\\'
                    OR c.oracle_id IN (SELECT oracle_id FROM card_fr WHERE fold LIKE ?3 ESCAPE '\\'))
               AND c.type_line NOT LIKE 'Token%'
             ORDER BY owned > 0 DESC, c.name LIKE ?2 ESCAPE '\\' DESC, c.name
             LIMIT 30",
        )?
        .query_map(params![like, starts, pattern(&crate::french::fold(q))], |r| {
            let copy: Option<String> = r.get(3)?;
            let any: Option<String> = r.get(4)?;
            let fr_type: Option<String> = if crate::i18n::french() { r.get(6)? } else { None };
            let type_line: String = r.get(2)?;
            Ok(CardHit { oracle_id: r.get(0)?, name: r.get(1)?, type_line: fr_type.unwrap_or(type_line), scryfall_id: copy.or(any), owned: r.get(5)? })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let decks = conn
        .prepare(
            "SELECT l.id, l.name, c.name,
                    (SELECT COALESCE(p.scryfall_id, s.preferred_printing) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                     WHERE cp.location_id = l.id AND p.oracle_id = s.oracle_id LIMIT 1),
                    COALESCE(s.preferred_printing, (SELECT scryfall_id FROM printing WHERE oracle_id = s.oracle_id LIMIT 1)),
                    (SELECT COALESCE(SUM(qty), 0) FROM deck_slot WHERE deck_id = l.id AND board <> 'maybe')
             FROM location l
             LEFT JOIN deck_slot s ON s.id = (SELECT id FROM deck_slot WHERE deck_id = l.id AND board = 'commander' ORDER BY id LIMIT 1)
             LEFT JOIN card c ON c.oracle_id = s.oracle_id
             WHERE l.kind = 'deck' AND (l.name LIKE ?1 ESCAPE '\\'
                   OR EXISTS (SELECT 1 FROM deck_slot s2 JOIN card c2 ON c2.oracle_id = s2.oracle_id
                              WHERE s2.deck_id = l.id AND s2.board = 'commander' AND c2.name LIKE ?1 ESCAPE '\\'))
             ORDER BY l.name COLLATE NOCASE",
        )?
        .query_map([&like], |r| {
            let copy: Option<String> = r.get(3)?;
            let listed: Option<String> = r.get(4)?;
            Ok(PlaceHit { id: r.get(0)?, name: r.get(1)?, commander: r.get(2)?, scryfall_id: copy.or(listed), cards: r.get(5)? })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let boxes = conn
        .prepare(
            "SELECT l.id, l.name, (SELECT COALESCE(SUM(qty), 0) FROM copy WHERE location_id = l.id)
             FROM location l WHERE l.kind = 'box' AND l.name LIKE ?1 ESCAPE '\\' ORDER BY l.name COLLATE NOCASE",
        )?
        .query_map([&like], |r| Ok(PlaceHit { id: r.get(0)?, name: r.get(1)?, commander: None, scryfall_id: None, cards: r.get(2)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    let profiles = conn
        .prepare("SELECT id, name, is_me FROM profile WHERE name LIKE ?1 ESCAPE '\\' ORDER BY name COLLATE NOCASE")?
        .query_map([&like], |r| Ok(ProfileHit { id: r.get(0)?, name: r.get(1)?, is_me: r.get(2)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;

    Ok(SearchResults { cards, decks, boxes, profiles })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn finds_cards_decks_boxes_and_profiles() {
        let conn = db::open_in_memory().unwrap();
        for (o, n) in [("o1", "Sol Ring"), ("o2", "Solemn Simulacrum"), ("o3", "Ratadrabik of Urborg")] {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana,
                                   keywords, game_changer, tokens, faces, updated_at)
                 VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
                params![o, n],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
                 VALUES (?1, ?2, 'tst', 'Test', '1', 'common', 'en', '{}', 0)",
                params![format!("p-{o}"), o],
            )
            .unwrap();
        }
        conn.execute("INSERT INTO location (id, name, kind, created_at) VALUES (1, 'Rata', 'deck', 0), (2, 'Solo box', 'box', 0)", []).unwrap();
        conn.execute("INSERT INTO deck (location_id) VALUES (1)", []).unwrap();
        conn.execute("INSERT INTO deck_slot (deck_id, oracle_id, qty, board) VALUES (1, 'o3', 1, 'commander'), (1, 'o1', 1, 'main')", []).unwrap();
        // Solemn is owned: it comes before Sol Ring.
        conn.execute("INSERT INTO copy (scryfall_id, location_id, qty) VALUES ('p-o2', 2, 1)", []).unwrap();
        conn.execute("INSERT INTO profile (name, created_at) VALUES ('Solène', 0)", []).unwrap();

        let r = search(&conn, "sol").unwrap();
        assert_eq!(r.cards.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), vec!["Solemn Simulacrum", "Sol Ring"]);
        assert_eq!(r.boxes.len(), 1);
        assert_eq!(r.profiles.len(), 1);
        assert!(r.decks.is_empty());
        // A deck by its commander's name, with its art.
        let r = search(&conn, "urborg").unwrap();
        assert_eq!((r.decks[0].name.as_str(), r.decks[0].cards, r.decks[0].scryfall_id.as_deref()), ("Rata", 2, Some("p-o3")));
        // LIKE's wildcards are plain characters.
        assert!(search(&conn, "%").unwrap().cards.is_empty());
    }
}
