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

/// Which deck an entry is for (None = no deck). Joins an entry already wished for that deck and printing.
pub fn set_deck(conn: &Connection, id: i64, deck_id: Option<i64>) -> Result<()> {
    let (oracle, pinned, qty, buy): (String, Option<String>, i64, bool) =
        conn.query_row("SELECT oracle_id, scryfall_id, qty, buy_first FROM wish_entry WHERE id = ?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
    let twin: Option<i64> = conn
        .query_row(
            "SELECT id FROM wish_entry WHERE oracle_id = ?1 AND deck_id IS ?2 AND scryfall_id IS ?3 AND id != ?4",
            params![oracle, deck_id, pinned, id],
            |r| r.get(0),
        )
        .optional()?;
    match twin {
        Some(t) => {
            conn.execute("UPDATE wish_entry SET qty = qty + ?1, buy_first = buy_first OR ?2 WHERE id = ?3", params![qty, buy, t])?;
            conn.execute("DELETE FROM wish_entry WHERE id = ?1", [id])?;
        }
        None => {
            conn.execute("UPDATE wish_entry SET deck_id = ?1 WHERE id = ?2", params![deck_id, id])?;
        }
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

// ---------- Shopping list for several decks ----------

#[derive(Debug, Clone, Serialize)]
pub struct ShopCard {
    pub oracle_id: String,
    pub name: String,
    /// Copies to buy.
    pub qty: i64,
    /// The cheapest known printing (its picture, price and Cardmarket page).
    pub scryfall_id: Option<String>,
    pub price: Option<f64>,
    pub cardmarket_url: String,
    /// The chosen decks that need it, and their ids (same order).
    pub decks: Vec<String>,
    pub deck_ids: Vec<i64>,
    /// Already on the wishlist.
    pub wished: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShoppingList {
    pub cards: Vec<ShopCard>,
    pub total_eur: f64,
    /// Cards to buy without a price.
    pub unpriced: i64,
}

/// What the chosen decks need that the collection does not have (real copies anywhere count), basic
/// lands and maybeboards left out. Each deck needs its own copy unless `one_each`: then a card
/// several decks use is bought once (to move between them).
pub fn shopping_list(conn: &Connection, decks: &[i64], one_each: bool) -> Result<ShoppingList> {
    use std::collections::BTreeMap;
    let mut need: BTreeMap<String, (String, i64, Vec<String>, Vec<i64>)> = BTreeMap::new();
    let mut st = conn.prepare(
        "SELECT s.oracle_id, c.name, l.name, SUM(s.qty), l.id FROM deck_slot s
         JOIN card c ON c.oracle_id = s.oracle_id JOIN location l ON l.id = s.deck_id
         WHERE s.deck_id = ?1 AND s.board <> 'maybe' AND c.type_line NOT LIKE 'Basic %'
         GROUP BY s.oracle_id",
    )?;
    for &d in decks {
        for row in st.query_map([d], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)))? {
            let (oracle, name, deck, qty, deck_id) = row?;
            let e = need.entry(oracle).or_insert((name, 0, Vec::new(), Vec::new()));
            e.1 = if one_each { e.1.max(qty) } else { e.1 + qty };
            e.2.push(deck);
            e.3.push(deck_id);
        }
    }
    let mut cards = Vec::new();
    for (oracle, (name, demand, decks, deck_ids)) in need {
        let owned: i64 = conn.query_row(
            "SELECT COALESCE(SUM(cp.qty), 0) FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
             WHERE p.oracle_id = ?1 AND NOT cp.is_proxy",
            [&oracle],
            |r| r.get(0),
        )?;
        if owned >= demand {
            continue;
        }
        let cheapest: Option<(String, Option<f64>, Option<String>)> = conn
            .query_row(
                "SELECT scryfall_id, price_eur, json_extract(raw, '$.purchase_uris.cardmarket') FROM printing
                 WHERE oracle_id = ?1 ORDER BY price_eur IS NULL, price_eur, lang = 'en' DESC LIMIT 1",
                [&oracle],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let wished: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM wish_entry WHERE oracle_id = ?1)", [&oracle], |r| r.get(0))?;
        let (sid, price, link) = match cheapest {
            Some((s, p, l)) => (Some(s), p, l),
            None => (None, None, None),
        };
        cards.push(ShopCard {
            cardmarket_url: link.map(|l| clean_link(&l)).unwrap_or_else(|| search_url(&name)),
            oracle_id: oracle,
            name,
            qty: demand - owned,
            scryfall_id: sid,
            price,
            decks,
            deck_ids,
            wished,
        });
    }
    cards.sort_by(|a, b| {
        let cost = |c: &ShopCard| c.price.unwrap_or(0.0) * c.qty as f64;
        cost(b).partial_cmp(&cost(a)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name))
    });
    let total: f64 = cards.iter().map(|c| c.price.unwrap_or(0.0) * c.qty as f64).sum::<f64>() + 0.0;
    let unpriced = cards.iter().filter(|c| c.price.is_none()).count() as i64;
    Ok(ShoppingList { cards, total_eur: (total * 100.0).round() / 100.0, unpriced })
}

/// Copies bought: the wishlist asks for that many fewer. The entry given first (if any), then the
/// card's other entries, the one for `deck` before the others; an entry down to 0 goes.
pub fn bought(conn: &Connection, oracle_id: &str, mut qty: i64, entry: Option<i64>, deck: Option<i64>) -> Result<()> {
    let ids: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT id, qty FROM wish_entry WHERE oracle_id = ?1
             ORDER BY id = ?2 DESC, deck_id IS ?3 DESC, added_at",
        )?
        .query_map(params![oracle_id, entry, deck], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    for (id, has) in ids {
        if qty <= 0 {
            break;
        }
        if has <= qty {
            conn.execute("DELETE FROM wish_entry WHERE id = ?1", [id])?;
        } else {
            conn.execute("UPDATE wish_entry SET qty = qty - ?1 WHERE id = ?2", params![qty, id])?;
        }
        qty -= has;
    }
    Ok(())
}

/// Puts the shopping list's cards that are not on the wishlist yet on it. Returns how many.
pub fn shopping_to_wishlist(conn: &Connection, decks: &[i64], one_each: bool, skip: &[String]) -> Result<i64> {
    let mut n = 0;
    for c in shopping_list(conn, decks, one_each)?.cards.iter().filter(|c| !c.wished && !skip.contains(&c.oracle_id)) {
        add(conn, &c.oracle_id, c.qty, None, None)?;
        n += 1;
    }
    Ok(n)
}

// ---------- Price drops ----------

/// A drop is noticed when today's price is this share of the 30-day average or less (30 % cheaper).
pub const DROP: f64 = 0.7;
/// Days of history needed before comparing (the average of a day or two says little).
pub const MIN_DAYS: i64 = 5;

pub fn today() -> i64 {
    now() / 86_400
}

/// Printings whose prices the wishlist uses: pinned ones, and every known printing of the others
/// (the cheapest is taken).
pub fn wished_printings(conn: &Connection) -> Result<Vec<String>> {
    let mut st = conn.prepare(
        "SELECT scryfall_id FROM wish_entry WHERE scryfall_id IS NOT NULL
         UNION
         SELECT p.scryfall_id FROM wish_entry e JOIN printing p ON p.oracle_id = e.oracle_id WHERE e.scryfall_id IS NULL",
    )?;
    let ids = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    Ok(ids)
}

/// Records each wished card's price for `day` (once a day; later the same day replaces it).
pub fn record_prices(conn: &Connection, day: i64) -> Result<()> {
    for e in list(conn)? {
        if let Some(p) = e.price {
            let pinned = if e.pinned { e.scryfall_id.as_str() } else { "" };
            conn.execute(
                "INSERT OR REPLACE INTO price_history (oracle_id, pinned, day, eur) VALUES (?1, ?2, ?3, ?4)",
                params![e.oracle_id, pinned, day, p],
            )?;
        }
    }
    conn.execute("DELETE FROM price_history WHERE day < ?1", [day - 90])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceDrop {
    pub oracle_id: String,
    pub name: String,
    pub scryfall_id: String,
    pub price: f64,
    /// Average over the 30 days before today.
    pub average: f64,
    /// How much cheaper, in percent (30 or more).
    pub percent: i64,
    pub cardmarket_url: String,
}

/// Wished cards (not bought since) now at least 30 % below their 30-day average.
pub fn price_drops(conn: &Connection, day: i64) -> Result<Vec<PriceDrop>> {
    let mut out: Vec<PriceDrop> = Vec::new();
    for e in list(conn)?.into_iter().filter(|e| e.owned == 0) {
        let Some(price) = e.price else { continue };
        let pinned = if e.pinned { e.scryfall_id.as_str() } else { "" };
        let (avg, days): (Option<f64>, i64) = conn.query_row(
            "SELECT AVG(eur), COUNT(*) FROM price_history WHERE oracle_id = ?1 AND pinned = ?2 AND day BETWEEN ?3 AND ?4",
            params![e.oracle_id, pinned, day - 30, day - 1],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let Some(avg) = avg.filter(|a| *a > 0.0 && days >= MIN_DAYS) else { continue };
        if price <= avg * DROP && !out.iter().any(|d| d.oracle_id == e.oracle_id) {
            out.push(PriceDrop {
                oracle_id: e.oracle_id,
                name: e.name,
                scryfall_id: e.scryfall_id,
                price,
                average: (avg * 100.0).round() / 100.0,
                percent: ((1.0 - price / avg) * 100.0).round() as i64,
                cardmarket_url: e.cardmarket_url,
            });
        }
    }
    out.sort_by(|a, b| b.percent.cmp(&a.percent));
    Ok(out)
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
    fn bought_lowers_the_wishlist() {
        let conn = db::open_in_memory().unwrap();
        card(&conn, "o1", "Sol Ring", "p1", 2.0);
        card(&conn, "o2", "Fire // Ice", "p3", 0.5);
        add(&conn, "o1", 3, None, None).unwrap();
        add(&conn, "o2", 1, None, None).unwrap();
        bought(&conn, "o1", 1, None, None).unwrap();
        let qty = |o: &str| list(&conn).unwrap().iter().filter(|e| e.oracle_id == o).map(|e| e.qty).sum::<i64>();
        assert_eq!((qty("o1"), qty("o2")), (2, 1));
        bought(&conn, "o1", 5, None, None).unwrap();
        assert_eq!((qty("o1"), qty("o2")), (0, 1), "down to 0: the entry goes");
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

    #[test]
    fn move_to_another_deck() {
        let conn = db::open_in_memory().unwrap();
        card(&conn, "o1", "Sol Ring", "p1", 2.0);
        conn.execute("INSERT INTO location (name, kind, created_at) VALUES ('Spock', 'deck', 0)", []).unwrap();
        let deck = conn.last_insert_rowid();
        add(&conn, "o1", 1, None, None).unwrap();
        let id = list(&conn).unwrap()[0].id;
        set_deck(&conn, id, Some(deck)).unwrap();
        let l = list(&conn).unwrap();
        assert_eq!((l.len(), l[0].deck_name.as_deref()), (1, Some("Spock")));
        // Another Sol Ring wished for no deck, starred, then moved to Spock too: one entry of 3.
        add(&conn, "o1", 2, None, None).unwrap();
        let other = list(&conn).unwrap().into_iter().find(|e| e.deck_id.is_none()).unwrap().id;
        set_buy_first(&conn, &[other], true).unwrap();
        set_deck(&conn, other, Some(deck)).unwrap();
        let l = list(&conn).unwrap();
        assert_eq!((l.len(), l[0].qty, l[0].buy_first), (1, 3, true));
    }

    #[test]
    fn price_drop_after_a_week() {
        let conn = db::open_in_memory().unwrap();
        card(&conn, "o1", "Sol Ring", "p1", 6.5);
        add(&conn, "o1", 1, None, None).unwrap();
        let day = 20_000;
        let history = |days: i64, eur: f64| {
            for d in 1..=days {
                conn.execute("INSERT OR REPLACE INTO price_history (oracle_id, pinned, day, eur) VALUES ('o1', '', ?1, ?2)", params![day - d, eur]).unwrap();
            }
        };
        // Too little history: nothing yet.
        history(3, 10.0);
        assert!(price_drops(&conn, day).unwrap().is_empty());
        // Ten days at 10 €, now 6.50 €: 35 % cheaper.
        history(10, 10.0);
        let d = price_drops(&conn, day).unwrap();
        assert_eq!((d.len(), d[0].percent, d[0].average), (1, 35, 10.0));
        // At 7.50 € (25 % cheaper) it is not a drop.
        conn.execute("UPDATE printing SET price_eur = 7.5", []).unwrap();
        assert!(price_drops(&conn, day).unwrap().is_empty());
        // Today's price is recorded, once a day.
        record_prices(&conn, day).unwrap();
        record_prices(&conn, day).unwrap();
        let n: i64 = conn.query_row("SELECT COUNT(*) FROM price_history WHERE day = ?1", [day], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        assert_eq!(wished_printings(&conn).unwrap(), vec!["p1".to_string()]);
    }

    #[test]
    fn shopping_list_for_two_decks() {
        let conn = db::open_in_memory().unwrap();
        card(&conn, "sol", "Sol Ring", "p-sol", 1.5);
        card(&conn, "orb", "Mox Orb", "p-orb", 10.0);
        for (id, name) in [(1, "A"), (2, "B"), (3, "Box")] {
            let kind = if name == "Box" { "box" } else { "deck" };
            conn.execute("INSERT INTO location (id, name, kind, created_at) VALUES (?1, ?2, ?3, 0)", params![id, name, kind]).unwrap();
            if kind == "deck" {
                conn.execute("INSERT INTO deck (location_id) VALUES (?1)", [id]).unwrap();
                conn.execute("INSERT INTO deck_slot (deck_id, oracle_id, qty) VALUES (?1, 'sol', 1), (?1, 'orb', 1)", [id]).unwrap();
            }
        }
        // One Sol Ring owned, in the box.
        conn.execute("INSERT INTO copy (scryfall_id, location_id, qty) VALUES ('p-sol', 3, 1)", []).unwrap();

        // A copy per deck: one more Sol Ring, two Orbs.
        let l = shopping_list(&conn, &[1, 2], false).unwrap();
        let got: Vec<(&str, i64)> = l.cards.iter().map(|c| (c.name.as_str(), c.qty)).collect();
        assert_eq!(got, vec![("Mox Orb", 2), ("Sol Ring", 1)]);
        assert_eq!(l.total_eur, 21.5);
        assert_eq!(l.cards[0].decks, vec!["A".to_string(), "B".to_string()]);
        // One of each: the owned Sol Ring is enough, one Orb.
        let l = shopping_list(&conn, &[1, 2], true).unwrap();
        assert_eq!(l.cards.iter().map(|c| (c.name.as_str(), c.qty)).collect::<Vec<_>>(), vec![("Mox Orb", 1)]);
        // One deck only.
        assert_eq!(shopping_list(&conn, &[1], false).unwrap().total_eur, 10.0);
        // To the wishlist, leaving out a card swiped away; then the rest, once.
        let orb = shopping_list(&conn, &[1, 2], false).unwrap().cards[0].oracle_id.clone();
        assert_eq!(shopping_to_wishlist(&conn, &[1, 2], false, &[orb]).unwrap(), 1);
        assert_eq!(shopping_to_wishlist(&conn, &[1, 2], false, &[]).unwrap(), 1);
        assert_eq!(shopping_to_wishlist(&conn, &[1, 2], false, &[]).unwrap(), 0);
        assert!(shopping_list(&conn, &[1], false).unwrap().cards.iter().all(|c| c.wished));
    }
}
