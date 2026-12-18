//! French card names, type lines and rules text, from Scryfall's French printings (Warren's choice:
//! the cards in French when the interface is). Display only: the English name stays the key
//! everywhere (EDHREC, Cardmarket, decklists, Commander Spellbook). Kept in `card_fr`, never synced.
//!
//! Scryfall's newest French printings often lack the type line, so a second search asks for an
//! older French printing (before mid-2024, when Scryfall still filled them) for those cards.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;
use crate::scryfall::Scryfall;

/// Cards asked in one Scryfall search (the query stays near 1,000 characters).
const BATCH: usize = 20;
/// A card without a full French text is asked again after this long (Scryfall fills them in).
const RECHECK: i64 = 30 * 86_400;
/// French printings before this date have their type lines filled in on Scryfall.
const OLD_PRINTINGS: &str = "2024-06-01";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FrFace {
    pub name: Option<String>,
    pub type_line: Option<String>,
    pub oracle_text: Option<String>,
    #[serde(default)]
    pub flavor_text: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct French {
    pub oracle_id: String,
    pub name: Option<String>,
    pub type_line: Option<String>,
    pub oracle_text: Option<String>,
    pub flavor_text: Option<String>,
    pub faces: Vec<FrFace>,
}

/// Lower case without accents, for search: "Épée de feu" → "epee de feu".
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.to_lowercase().chars() {
        match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => out.push('a'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'î' | 'ï' | 'í' | 'ì' => out.push('i'),
            'ô' | 'ö' | 'ó' | 'ò' | 'õ' => out.push('o'),
            'ù' | 'û' | 'ü' | 'ú' => out.push('u'),
            'ÿ' => out.push('y'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            '’' | '‘' => out.push('\''),
            c => out.push(c),
        }
    }
    out
}

/// Scryfall writes some French type lines "Créature légendaire : zombie", others with a dash.
fn tidy_type(t: &str) -> String {
    if t.contains('—') { t.to_string() } else { t.replacen(" : ", " — ", 1) }
}

fn text(v: &Value, key: &str) -> Option<String> {
    v[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn oracle_of(card: &Value) -> Option<String> {
    text(card, "oracle_id").or_else(|| card["card_faces"].get(0).and_then(|f| text(f, "oracle_id")))
}

/// The French texts of one printing as Scryfall sends it.
pub fn from_scryfall(card: &Value) -> Option<French> {
    let oracle_id = oracle_of(card)?;
    let faces: Vec<FrFace> = card["card_faces"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|f| FrFace {
                    name: text(f, "printed_name"),
                    type_line: text(f, "printed_type_line").map(|t| tidy_type(&t)),
                    oracle_text: text(f, "printed_text"),
                    flavor_text: text(f, "flavor_text"),
                })
                .collect()
        })
        .unwrap_or_default();
    let joined = |pick: fn(&FrFace) -> &Option<String>, sep: &str| -> Option<String> {
        let parts: Vec<&str> = faces.iter().filter_map(|f| pick(f).as_deref()).collect();
        (!faces.is_empty() && parts.len() == faces.len()).then(|| parts.join(sep))
    };
    Some(French {
        oracle_id,
        name: text(card, "printed_name").or_else(|| joined(|f| &f.name, " // ")),
        type_line: text(card, "printed_type_line").map(|t| tidy_type(&t)).or_else(|| joined(|f| &f.type_line, " // ")),
        oracle_text: text(card, "printed_text"),
        flavor_text: text(card, "flavor_text").or_else(|| joined(|f| &f.flavor_text, "\n")),
        faces,
    })
}

/// Type lines (and flavour text) from an older printing, where the newer one has none.
fn fill_types(fr: &mut French, older: &French) {
    if fr.type_line.is_none() {
        fr.type_line = older.type_line.clone();
    }
    if fr.flavor_text.is_none() {
        fr.flavor_text = older.flavor_text.clone();
    }
    for (i, f) in fr.faces.iter_mut().enumerate() {
        if f.type_line.is_none() {
            f.type_line = older.faces.get(i).and_then(|o| o.type_line.clone());
        }
        if f.flavor_text.is_none() {
            f.flavor_text = older.faces.get(i).and_then(|o| o.flavor_text.clone());
        }
    }
}

fn complete(fr: &French) -> bool {
    fr.name.is_some() && fr.type_line.is_some()
}

/// Cards of the collection (and decks, lists…) whose French is not known yet, or incomplete and
/// last asked more than a month ago.
pub fn missing(conn: &Connection, now: i64) -> Result<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT c.oracle_id FROM card c LEFT JOIN card_fr f ON f.oracle_id = c.oracle_id
         WHERE c.type_line NOT LIKE 'Token%'
           AND (f.oracle_id IS NULL OR ((f.name IS NULL OR f.type_line IS NULL) AND f.checked_at < ?1))
         ORDER BY c.oracle_id",
    )?;
    let ids = st.query_map([now - RECHECK], |r| r.get(0))?.collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(ids)
}

fn query(ids: &[String], extra: &str) -> String {
    let list: Vec<String> = ids.iter().map(|id| format!("oracleid:{id}")).collect();
    format!("lang:fr {extra}({})", list.join(" or "))
}

/// Asks Scryfall for the French of these cards (two searches per 20 cards at most). Cards Scryfall
/// has no French printing for come back with no name.
pub async fn fetch(scry: &Scryfall, ids: &[String]) -> Result<Vec<French>> {
    let mut out = Vec::new();
    for chunk in ids.chunks(BATCH) {
        let mut found: HashMap<String, French> = HashMap::new();
        for card in scry.search_raw(&query(chunk, "")).await? {
            if let Some(fr) = from_scryfall(&card) {
                found.entry(fr.oracle_id.clone()).or_insert(fr);
            }
        }
        let untyped: Vec<String> = found.values().filter(|f| f.name.is_some() && !complete(f)).map(|f| f.oracle_id.clone()).collect();
        if !untyped.is_empty() {
            for card in scry.search_raw(&query(&untyped, &format!("date<{OLD_PRINTINGS} "))).await? {
                if let Some(older) = from_scryfall(&card) {
                    if let Some(fr) = found.get_mut(&older.oracle_id) {
                        fill_types(fr, &older);
                    }
                }
            }
        }
        for id in chunk {
            out.push(found.remove(id).unwrap_or_else(|| French { oracle_id: id.clone(), ..Default::default() }));
        }
    }
    Ok(out)
}

pub fn store(conn: &Connection, list: &[French], now: i64) -> Result<()> {
    let mut st = conn.prepare(
        "INSERT OR REPLACE INTO card_fr (oracle_id, name, fold, type_line, oracle_text, faces, checked_at, flavor_text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for f in list {
        st.execute(params![
            f.oracle_id,
            f.name,
            f.name.as_deref().map(fold),
            f.type_line,
            f.oracle_text,
            serde_json::to_string(&f.faces)?,
            now,
            f.flavor_text
        ])?;
    }
    Ok(())
}

/// Every French name known, for the interface: [oracle id, English name, French name].
pub fn names(conn: &Connection) -> Result<Vec<(String, String, String)>> {
    let mut st = conn.prepare(
        "SELECT c.oracle_id, c.name, f.name FROM card_fr f JOIN card c ON c.oracle_id = f.oracle_id WHERE f.name IS NOT NULL",
    )?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// How far the French names are: cards known in French, cards Scryfall has no French for, cards
/// still to ask (Settings › Data).
#[derive(Debug, Clone, Serialize)]
pub struct Status {
    pub french: i64,
    pub none: i64,
    pub waiting: i64,
}

pub fn status(conn: &Connection) -> Result<Status> {
    let (french, none): (i64, i64) = conn.query_row(
        "SELECT COUNT(f.name), COUNT(*) - COUNT(f.name) FROM card_fr f JOIN card c ON c.oracle_id = f.oracle_id",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let waiting = conn.query_row(
        "SELECT COUNT(*) FROM card c LEFT JOIN card_fr f ON f.oracle_id = c.oracle_id
         WHERE c.type_line NOT LIKE 'Token%' AND f.oracle_id IS NULL",
        [],
        |r| r.get(0),
    )?;
    Ok(Status { french, none, waiting })
}

/// One card's French (card details), if known.
pub fn of(conn: &Connection, oracle_id: &str) -> Result<Option<French>> {
    Ok(conn
        .query_row(
            "SELECT name, type_line, oracle_text, faces, flavor_text FROM card_fr WHERE oracle_id = ?1 AND name IS NOT NULL",
            [oracle_id],
            |r| {
                let faces: String = r.get(3)?;
                Ok(French {
                    oracle_id: oracle_id.to_string(),
                    name: r.get(0)?,
                    type_line: r.get(1)?,
                    oracle_text: r.get(2)?,
                    flavor_text: r.get(4)?,
                    faces: serde_json::from_str(&faces).unwrap_or_default(),
                })
            },
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    #[ignore = "calls Scryfall"]
    async fn live_sol_ring_in_french() {
        let scry = Scryfall::new().unwrap();
        let ids = vec!["6ad8011d-3471-4369-9d68-b264cc027487".to_string(), "00000000-0000-0000-0000-000000000000".to_string()];
        let list = fetch(&scry, &ids).await.unwrap();
        assert_eq!(list[0].name.as_deref(), Some("Anneau solaire"));
        assert_eq!(list[0].type_line.as_deref(), Some("Artefact"));
        assert!(list[0].oracle_text.as_deref().unwrap_or("").contains("Ajoutez"));
        assert_eq!(list[1].name, None);
    }

    #[test]
    fn folds_accents_for_search() {
        assert_eq!(fold("Épée de Feu et de Glace"), "epee de feu et de glace");
        assert_eq!(fold("Cœur d’ours"), "coeur d'ours");
    }

    #[test]
    fn reads_a_french_printing_and_fills_type_lines_from_an_older_one() {
        let new: Value = serde_json::json!({
            "oracle_id": "o1", "lang": "fr", "name": "Sol Ring", "printed_name": "Anneau solaire",
            "printed_text": "{T} : Ajoutez {C}{C}."
        });
        let old: Value = serde_json::json!({
            "oracle_id": "o1", "printed_name": "Anneau solaire", "printed_type_line": "Artefact",
            "flavor_text": "Un anneau pour les gouverner tous."
        });
        let mut fr = from_scryfall(&new).unwrap();
        assert_eq!(fr.name.as_deref(), Some("Anneau solaire"));
        assert!(!complete(&fr));
        fill_types(&mut fr, &from_scryfall(&old).unwrap());
        assert_eq!(fr.type_line.as_deref(), Some("Artefact"));
        assert_eq!(fr.oracle_text.as_deref(), Some("{T} : Ajoutez {C}{C}."));
        assert_eq!(fr.flavor_text.as_deref(), Some("Un anneau pour les gouverner tous."));

        let dfc: Value = serde_json::json!({
            "card_faces": [
                {"oracle_id": "o2", "printed_name": "Espion des secrets", "printed_type_line": "Créature : humain et sorcier", "printed_text": "Au début…"},
                {"printed_name": "Aberration insectoïde", "printed_type_line": "Créature — humain et insecte"}
            ]
        });
        let fr = from_scryfall(&dfc).unwrap();
        assert_eq!(fr.oracle_id, "o2");
        assert_eq!(fr.name.as_deref(), Some("Espion des secrets // Aberration insectoïde"));
        assert_eq!(fr.faces[0].type_line.as_deref(), Some("Créature — humain et sorcier"));
    }

    #[test]
    fn stores_and_asks_again_only_what_is_incomplete() {
        let conn = db::open_in_memory().unwrap();
        for (o, n) in [("o1", "Sol Ring"), ("o2", "Nothing French")] {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana, keywords,
                                   game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
                params![o, n],
            )
            .unwrap();
        }
        assert_eq!(missing(&conn, 1000).unwrap(), vec!["o1", "o2"]);
        let sol = French { oracle_id: "o1".into(), name: Some("Anneau solaire".into()), type_line: Some("Artefact".into()), ..Default::default() };
        let none = French { oracle_id: "o2".into(), ..Default::default() };
        store(&conn, &[sol, none], 1000).unwrap();
        assert!(missing(&conn, 1000).unwrap().is_empty());
        assert_eq!(missing(&conn, 1000 + RECHECK + 1).unwrap(), vec!["o2"]);
        assert_eq!(names(&conn).unwrap(), vec![("o1".into(), "Sol Ring".into(), "Anneau solaire".into())]);
        assert_eq!(of(&conn, "o1").unwrap().unwrap().type_line.as_deref(), Some("Artefact"));
        let st = status(&conn).unwrap();
        assert_eq!((st.french, st.none, st.waiting), (1, 1, 0));
        assert!(of(&conn, "o2").unwrap().is_none());
    }
}
