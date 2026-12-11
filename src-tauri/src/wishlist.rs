//! The wishlist: cards to buy. An entry is a card (any printing will do) unless a printing is
//! pinned; it may say which deck it is for. Prices are Scryfall's euro prices (from Cardmarket).
//! Nothing here talks to Cardmarket: links open its pages in the browser, and the export is text
//! to paste into a Cardmarket wants list by hand.

use crate::decks::{self, Status};
use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct WishEntry {
    pub id: i64,
    pub oracle_id: String,
    pub name: String,
    pub type_line: String,
    /// The pinned printing, or a printing to show.
    pub scryfall_id: String,
    pub pinned: bool,
    pub set_code: String,
    pub collector_number: String,
    pub qty: i64,
    pub deck_id: Option<i64>,
    pub deck_name: Option<String>,
    /// Euro price of one: the pinned printing's, else the cheapest printing's.
    pub price: Option<f64>,
    /// Cardmarket page: Scryfall's link for the printing, else a search by name.
    pub cardmarket_url: String,
    /// Real copies already in the collection (it may have been bought since).
    pub owned: i64,
    /// Marked "Buy first" (listed first).
    pub buy_first: bool,
}

pub(crate) fn search_url(name: &str) -> String {
    let front = name.split(" // ").next().unwrap_or(name);
    let q: String = url_encode(front);
    format!("https://www.cardmarket.com/en/Magic/Products/Search?searchString={q}")
}

/// Scryfall's Cardmarket link without its tracking part (`referrer`, `utm_…`): only the
/// product number is kept. Cardmarket's firewall refused the full link opened from the phone.
pub(crate) fn clean_link(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else { return url.to_string() };
    let kept: Vec<&str> = query.split('&').filter(|p| p.starts_with("idProduct=")).collect();
    if kept.is_empty() {
        base.to_string()
    } else {
        format!("{base}?{}", kept.join("&"))
    }
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn list(conn: &Connection) -> Result<Vec<WishEntry>> {
    let mut st = conn.prepare(
        "SELECT e.id, e.oracle_id, c.name, c.type_line, e.scryfall_id, e.qty, e.deck_id, l.name,
                COALESCE(e.scryfall_id,
                  (SELECT scryfall_id FROM printing WHERE oracle_id = e.oracle_id
                   ORDER BY lang = 'en' DESC, price_eur IS NULL, price_eur LIMIT 1)) AS shown,
                CASE WHEN e.scryfall_id IS NOT NULL
                     THEN (SELECT price_eur FROM printing WHERE scryfall_id = e.scryfall_id)
                     ELSE (SELECT MIN(price_eur) FROM printing WHERE oracle_id = e.oracle_id) END,
                (SELECT json_extract(raw, '$.purchase_uris.cardmarket') FROM printing
                 WHERE scryfall_id = e.scryfall_id),
                (SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 WHERE p.oracle_id = e.oracle_id AND NOT cp.is_proxy),
                e.buy_first
         FROM wish_entry e JOIN card c ON c.oracle_id = e.oracle_id
         LEFT JOIN location l ON l.id = e.deck_id
         ORDER BY e.buy_first DESC, c.name, e.id",
    )?;
    let rows = st
        .query_map([], |r| {
            let name: String = r.get(2)?;
            let pinned: Option<String> = r.get(4)?;
            let link: Option<String> = r.get(10)?;
            Ok(WishEntry {
                id: r.get(0)?,
                oracle_id: r.get(1)?,
                cardmarket_url: link.map(|l| clean_link(&l)).unwrap_or_else(|| search_url(&name)),
                name,
                type_line: r.get(3)?,
                pinned: pinned.is_some(),
                qty: r.get(5)?,
                deck_id: r.get(6)?,
                deck_name: r.get(7)?,
                scryfall_id: r.get(8)?,
                set_code: String::new(),
                collector_number: String::new(),
                price: r.get(9)?,
                owned: r.get(11)?,
                buy_first: r.get(12)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = rows;
    for e in &mut out {
        if let Some((set, num)) = conn
            .query_row(
                "SELECT set_code, collector_number FROM printing WHERE scryfall_id = ?1",
                [&e.scryfall_id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
        {
            e.set_code = set;
            e.collector_number = num;
        }
    }
    Ok(out)
}

/// Adds a card (more copies when the same card is already wished for the same deck and printing).
pub fn add(conn: &Connection, oracle_id: &str, qty: i64, deck_id: Option<i64>, pinned: Option<&str>) -> Result<()> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM wish_entry WHERE oracle_id = ?1 AND deck_id IS ?2 AND scryfall_id IS ?3",
            params![oracle_id, deck_id, pinned],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => conn.execute("UPDATE wish_entry SET qty = qty + ?1 WHERE id = ?2", params![qty.max(1), id])?,
        None => conn.execute(
            "INSERT INTO wish_entry (oracle_id, scryfall_id, qty, deck_id, added_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![oracle_id, pinned, qty.max(1), deck_id, now()],
        )?,
    };
    Ok(())
}

/// Changes the quantity and the pinned printing (None = any printing).
pub fn update(conn: &Connection, id: i64, qty: i64, pinned: Option<&str>) -> Result<()> {
    conn.execute("UPDATE wish_entry SET qty = ?1, scryfall_id = ?2 WHERE id = ?3", params![qty.max(1), pinned, id])?;
    Ok(())
}

/// Marks entries "Buy first" (or not).
pub fn set_buy_first(conn: &Connection, ids: &[i64], on: bool) -> Result<()> {
    for id in ids {
        conn.execute("UPDATE wish_entry SET buy_first = ?1 WHERE id = ?2 AND buy_first != ?1", params![on, id])?;
    }
    Ok(())
}

pub fn remove(conn: &Connection, ids: &[i64]) -> Result<()> {
    for id in ids {
        conn.execute("DELETE FROM wish_entry WHERE id = ?1", [id])?;
    }
    Ok(())
}

/// Adds the deck's missing cards (no real copy anywhere; basic lands left out). Returns how many,
/// without counting cards already wished for that deck.
pub fn add_missing(conn: &Connection, deck_id: i64) -> Result<i64> {
    let view = decks::deck_view(conn, deck_id)?;
    let mut n = 0;
    for s in view.slots.iter().filter(|s| s.board != "maybe" && s.status == Status::Missing && !s.type_line.starts_with("Basic ")) {
        let want = (s.qty - s.here - s.proxies).max(1);
        let already: i64 = conn.query_row(
            "SELECT COALESCE(SUM(qty), 0) FROM wish_entry WHERE oracle_id = ?1 AND deck_id = ?2",
            params![s.oracle_id, deck_id],
            |r| r.get(0),
        )?;
        if want > already {
            add(conn, &s.oracle_id, want - already, Some(deck_id), None)?;
            n += want - already;
        }
    }
    Ok(n)
}

/// The list as text ("2 Sol Ring"), one line per card, for a Cardmarket wants list.
pub fn export_text(conn: &Connection, ids: Option<&[i64]>) -> Result<String> {
    let mut by_name: Vec<(String, i64)> = Vec::new();
    for e in list(conn)?.into_iter().filter(|e| ids.is_none_or(|ids| ids.contains(&e.id))) {
        let name = e.name.split(" // ").next().unwrap_or(&e.name).to_string();
        match by_name.iter_mut().find(|(n, _)| *n == name) {
            Some((_, q)) => *q += e.qty,
            None => by_name.push((name, e.qty)),
        }
    }
    Ok(by_name.iter().map(|(n, q)| format!("{q} {n}\n")).collect())
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn card(conn: &Connection, oracle: &str, name: &str, sid: &str, price: f64) {
        conn.execute(
            "INSERT OR IGNORE INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana,
                                         keywords, game_changer, tokens, faces, updated_at)
             VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
            params![oracle, name],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, price_eur, raw, updated_at)
             VALUES (?1, ?2, 'tst', 'Test', '1', 'common', 'en', ?3, ?4, 0)",
            params![sid, oracle, price, format!(r#"{{"purchase_uris":{{"cardmarket":"https://cm.example/{sid}"}}}}"#)],
        )
        .unwrap();
    }

    #[test]
    fn add_merge_pin_export() {
        let conn = db::open_in_memory().unwrap();
        card(&conn, "o1", "Sol Ring", "p1", 2.0);
        card(&conn, "o1", "Sol Ring", "p2", 1.0);
        card(&conn, "o2", "Fire // Ice", "p3", 0.5);
        add(&conn, "o1", 1, None, None).unwrap();
        add(&conn, "o1", 2, None, None).unwrap();
        add(&conn, "o2", 1, None, None).unwrap();
        let l = list(&conn).unwrap();
        assert_eq!(l.len(), 2);
        let sol = l.iter().find(|e| e.name == "Sol Ring").unwrap();
        assert_eq!((sol.qty, sol.price, sol.pinned), (3, Some(1.0), false));
        assert!(sol.cardmarket_url.contains("Search?searchString=Sol+Ring"));
        assert_eq!(
            clean_link("https://www.cardmarket.com/en/Magic/Products?idProduct=918538&referrer=scryfall&utm_campaign=card_prices&utm_medium=text&utm_source=scryfall"),
            "https://www.cardmarket.com/en/Magic/Products?idProduct=918538"
        );
        assert_eq!(clean_link("https://www.cardmarket.com/en/Magic/Products/Singles/X?utm_source=scryfall"), "https://www.cardmarket.com/en/Magic/Products/Singles/X");
        update(&conn, sol.id, 1, Some("p1")).unwrap();
        let sol = list(&conn).unwrap().into_iter().find(|e| e.name == "Sol Ring").unwrap();
        assert_eq!((sol.qty, sol.price, sol.pinned, sol.cardmarket_url.as_str()), (1, Some(2.0), true, "https://cm.example/p1"));
        assert_eq!(export_text(&conn, None).unwrap(), "1 Fire\n1 Sol Ring\n");
        remove(&conn, &[sol.id]).unwrap();
        assert_eq!(list(&conn).unwrap().len(), 1);
    }
}
