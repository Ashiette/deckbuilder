//! Everything the Home screen shows, gathered in one call (phase 13): the collection bar, decks
//! with their game record, the quick actions' counts, "Your games" and the Pending items.

use crate::decks::{self, DeckTile};
use crate::error::Result;
use crate::games;
use crate::tags::Tags;
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize, Default, Clone, PartialEq)]
pub struct Record {
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
    /// Unix time of the last game.
    pub last_played: Option<i64>,
    /// Table size of the last game.
    pub last_players: Option<i64>,
    pub last_result: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct HomeDeck {
    #[serde(flatten)]
    pub tile: DeckTile,
    pub record: Record,
}

#[derive(Debug, Serialize, Default)]
pub struct Collection {
    /// Real cards (proxies left out), counting quantities.
    pub cards: i64,
    /// Euro value of those cards (foil prices for foils).
    pub value: f64,
    /// Cards per colour: W, U, B, R, G, M (multicolour), C (colourless), in that order.
    pub colors: Vec<(String, i64)>,
}

#[derive(Debug, Serialize, Default)]
pub struct YourGames {
    pub games: i64,
    pub wins: i64,
    pub this_month: i64,
    /// Different decks played.
    pub decks: i64,
    /// The last 20 results, oldest first: "win", "loss" or "draw".
    pub last: Vec<String>,
    /// The current run of the latest result ("win", 3 = three wins in a row).
    pub streak: Option<(String, i64)>,
}

#[derive(Debug, Serialize)]
pub struct Nemesis {
    pub name: String,
    pub their_wins: i64,
    pub games: i64,
}

#[derive(Debug, Serialize)]
pub struct Home {
    pub collection: Collection,
    /// Every deck (planned ones included), sorted by name.
    pub decks: Vec<HomeDeck>,
    /// Deck ids, most played first (decks with logged games only).
    pub most_played: Vec<i64>,
    /// Deck ids by last game, latest first.
    pub recently_played: Vec<i64>,
    pub games: YourGames,
    /// Cards in the collection that can lead a deck (for "Build a new deck").
    pub owned_commanders: i64,
    /// Cards the decks ask for and nobody owns, and in how many decks.
    pub missing_cards: i64,
    pub missing_decks: i64,
    pub wishlist_cards: i64,
    pub wishlist_value: f64,
    /// Up to three printings to fan out on the "Cards missing" and "Wishlist" tiles.
    pub missing_preview: Vec<String>,
    pub wishlist_preview: Vec<String>,
    /// Pending: proxies ticked to print, shared cards to sort out, the opponent who beat you most.
    pub proxies_to_print: i64,
    pub shared_to_sort: i64,
    pub nemesis: Option<Nemesis>,
    /// Wished cards now 30 % or more below their 30-day average.
    pub price_drops: Vec<crate::wishlist::PriceDrop>,
}

fn collection(conn: &Connection) -> Result<Collection> {
    let mut c = Collection::default();
    let mut per: HashMap<String, i64> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT k.colors, SUM(cp.qty),
                SUM(cp.qty * COALESCE(CASE WHEN cp.finish = 'normal' THEN p.price_eur ELSE COALESCE(p.price_eur_foil, p.price_eur) END, 0))
         FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN card k ON k.oracle_id = p.oracle_id
         WHERE NOT cp.is_proxy GROUP BY k.colors",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))?;
    for row in rows {
        let (colors, n, value) = row?;
        c.cards += n;
        c.value += value;
        let key = match colors.len() {
            0 => "C".to_string(),
            1 => colors,
            _ => "M".to_string(),
        };
        *per.entry(key).or_default() += n;
    }
    c.colors = ["W", "U", "B", "R", "G", "M", "C"].iter().map(|k| (k.to_string(), per.get(*k).copied().unwrap_or(0))).collect();
    Ok(c)
}

/// The Decks tab's list: every deck with its game record.
pub fn deck_list(conn: &Connection) -> Result<Vec<HomeDeck>> {
    let mut records = records(conn)?;
    Ok(decks::deck_tiles(conn)?
        .into_iter()
        .map(|tile| {
            let record = records.remove(&tile.id).unwrap_or_default();
            HomeDeck { tile, record }
        })
        .collect())
}

/// Per deck: its games, wins, losses, and the last game.
fn records(conn: &Connection) -> Result<HashMap<i64, Record>> {
    let mut out: HashMap<i64, Record> = HashMap::new();
    let mut st = conn.prepare("SELECT deck_id, result, played_at, players FROM game WHERE deck_id IS NOT NULL ORDER BY played_at, id")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?;
    for row in rows {
        let (deck, result, at, players) = row?;
        let r = out.entry(deck).or_default();
        r.games += 1;
        match result.as_str() {
            "win" => r.wins += 1,
            "loss" => r.losses += 1,
            _ => r.draws += 1,
        }
        r.last_played = Some(at);
        r.last_players = Some(players);
        r.last_result = Some(result);
    }
    Ok(out)
}

fn your_games(conn: &Connection, now: i64) -> Result<YourGames> {
    let mut st = conn.prepare("SELECT result, played_at, deck_id FROM game ORDER BY played_at, id")?;
    let rows: Vec<(String, i64, Option<i64>)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    let month = |t: i64| {
        let days = t.div_euclid(86_400);
        // Civil date from days since 1970 (Howard Hinnant's algorithm), to compare year and month.
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        (y, m)
    };
    let mut g = YourGames { games: rows.len() as i64, ..Default::default() };
    g.wins = rows.iter().filter(|r| r.0 == "win").count() as i64;
    g.this_month = rows.iter().filter(|r| month(r.1) == month(now)).count() as i64;
    let mut decks: Vec<i64> = rows.iter().filter_map(|r| r.2).collect();
    decks.sort();
    decks.dedup();
    g.decks = decks.len() as i64;
    g.last = rows.iter().rev().take(20).rev().map(|r| r.0.clone()).collect();
    if let Some(latest) = rows.last() {
        let n = rows.iter().rev().take_while(|r| r.0 == latest.0).count() as i64;
        g.streak = Some((latest.0.clone(), n));
    }
    Ok(g)
}

pub fn home(conn: &Connection) -> Result<Home> {
    let tiles = decks::deck_tiles(conn)?;
    let records = records(conn)?;
    let mut decks: Vec<HomeDeck> = tiles
        .into_iter()
        .map(|t| {
            let record = records.get(&t.id).cloned().unwrap_or_default();
            HomeDeck { tile: t, record }
        })
        .collect();
    decks.sort_by(|a, b| a.tile.name.to_lowercase().cmp(&b.tile.name.to_lowercase()));
    let most_played = games::most_played(conn)?.into_iter().map(|(id, _)| id).collect();
    let mut recent: Vec<(&HomeDeck, i64)> = decks.iter().filter_map(|d| d.record.last_played.map(|t| (d, t))).collect();
    recent.sort_by(|a, b| b.1.cmp(&a.1));
    let recently_played = recent.into_iter().map(|(d, _)| d.tile.id).collect();

    let tags = Tags::load(conn)?;
    let mut st = conn.prepare(
        "SELECT DISTINCT k.oracle_id, k.type_line, COALESCE(k.oracle_text, '')
         FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN card k ON k.oracle_id = p.oracle_id
         WHERE NOT cp.is_proxy",
    )?;
    let owned: Vec<(String, String, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    let owned_commanders = owned.iter().filter(|(o, t, x)| tags.can_lead(o, t, x)).count() as i64;

    let real_decks = decks.iter().filter(|d| !d.tile.planned);
    let (missing_cards, missing_decks) =
        real_decks.fold((0, 0), |(n, d), x| if x.tile.missing > 0 { (n + x.tile.missing, d + 1) } else { (n, d) });

    let wish = crate::wishlist::list(conn)?;
    let wishlist_cards = wish.iter().map(|w| w.qty).sum();
    let wishlist_value = wish.iter().map(|w| w.price.unwrap_or(0.0) * w.qty as f64).sum();

    let wishlist_preview = wish.iter().take(3).map(|w| w.scryfall_id.clone()).collect();
    // Cards a deck asks for with no copy anywhere (not even a proxy), most expensive first.
    let missing_preview = conn
        .prepare(
            "SELECT COALESCE(s.preferred_printing,
                      (SELECT scryfall_id FROM printing WHERE oracle_id = s.oracle_id ORDER BY lang = 'en' DESC LIMIT 1))
             FROM deck_slot s JOIN card k ON k.oracle_id = s.oracle_id
             WHERE s.board != 'maybe' AND k.type_line NOT LIKE 'Basic Land%'
               AND EXISTS (SELECT 1 FROM copy WHERE location_id = s.deck_id)
               AND NOT EXISTS (SELECT 1 FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id WHERE p.oracle_id = s.oracle_id)
             GROUP BY s.oracle_id
             ORDER BY (SELECT MAX(price_eur) FROM printing WHERE oracle_id = s.oracle_id) DESC LIMIT 3",
        )?
        .query_map([], |r| r.get::<_, Option<String>>(0))?
        .filter_map(|r| r.transpose())
        .collect::<std::result::Result<Vec<String>, _>>()?;
    let proxies_to_print: i64 = conn.query_row("SELECT COALESCE(SUM(qty), 0) FROM proxy_entry WHERE selected", [], |r| r.get(0))?;
    let shared_to_sort = crate::library::shared_count(conn)? as i64;
    // Nemesis: the opponent who won most often against you (at least two wins).
    let nemesis = games::profiles(conn)?
        .into_iter()
        .filter(|p| !p.is_me && p.their_wins >= 2)
        .max_by_key(|p| (p.their_wins, -p.games))
        .map(|p| Nemesis { name: p.name, their_wins: p.their_wins, games: p.games });

    Ok(Home {
        collection: collection(conn)?,
        decks,
        most_played,
        recently_played,
        games: your_games(conn, crate::db::now())?,
        owned_commanders,
        missing_cards,
        missing_decks,
        wishlist_cards,
        wishlist_value,
        missing_preview,
        wishlist_preview,
        proxies_to_print,
        shared_to_sort,
        nemesis,
        price_drops: crate::wishlist::price_drops(conn, crate::wishlist::today())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::games::{save_game, GameInput};

    fn deck(conn: &Connection, name: &str) -> i64 {
        conn.execute("INSERT INTO location (name, kind, created_at) VALUES (?1, 'deck', 0)", [name]).unwrap();
        let id = conn.last_insert_rowid();
        conn.execute("INSERT INTO deck (location_id) VALUES (?1)", [id]).unwrap();
        id
    }

    fn play(conn: &Connection, deck: i64, result: &str, at: i64) {
        let g = GameInput { id: None, deck_id: Some(deck), result: result.into(), players: 4, opponents: vec![], played_at: at, turns: None, note: String::new() };
        save_game(conn, &g).unwrap();
    }

    #[test]
    fn records_order_and_streak() {
        let conn = db::open_in_memory().unwrap();
        let a = deck(&conn, "Atraxa");
        let b = deck(&conn, "Teysa");
        let _c = deck(&conn, "Spock");
        play(&conn, a, "win", 100);
        play(&conn, a, "loss", 200);
        play(&conn, b, "win", 300);
        play(&conn, b, "win", 400);
        play(&conn, a, "win", 150);
        let h = home(&conn).unwrap();
        assert_eq!(h.decks.len(), 3);
        let ra = &h.decks.iter().find(|d| d.tile.id == a).unwrap().record;
        assert_eq!((ra.games, ra.wins, ra.losses, ra.last_played, ra.last_result.as_deref()), (3, 2, 1, Some(200), Some("loss")));
        assert_eq!(h.most_played, vec![a, b]);
        assert_eq!(h.recently_played, vec![b, a], "Spock never played");
        assert_eq!(h.games.last, vec!["win", "win", "loss", "win", "win"]);
        assert_eq!(h.games.streak, Some(("win".into(), 2)));
        assert_eq!((h.games.games, h.games.wins, h.games.decks), (5, 4, 2));
        assert!(h.nemesis.is_none());
        assert_eq!(h.collection.colors.len(), 7);
    }
}
