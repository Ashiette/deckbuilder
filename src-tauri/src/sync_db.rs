//! The database side of sync (and of full backups): turning local records into the shared wire
//! format (`deckbuilder_sync::Change`) and applying records received from elsewhere.
//!
//! Records refer to each other by permanent ID (`uid`), never by the local row number, since
//! row numbers differ between devices. Scryfall data (cards, printings) is not synced: each
//! device fetches what it lacks before applying (`missing_scryfall`).

use crate::db::now;
use crate::error::{Error, Result};
use deckbuilder_sync::{Change, TABLES};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use serde_json::{json, Value};

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------- State ----------

#[derive(Debug, Clone, Serialize)]
pub struct SyncState {
    pub device: String,
    pub device_name: String,
    pub tracking: bool,
    pub last_pushed: i64,
    pub last_pull: u64,
    pub url: Option<String>,
    /// Never sent to the interface in full (see `has_token`).
    #[serde(skip)]
    pub token: Option<String>,
    pub has_token: bool,
    pub last_sync_at: Option<i64>,
    /// Local changes not sent yet.
    pub pending: i64,
    pub conflicts: i64,
}

pub fn state(conn: &Connection) -> Result<SyncState> {
    let pending: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT tbl || uid) FROM change_log WHERE seq > (SELECT last_pushed FROM sync_state)",
        [],
        |r| r.get(0),
    )?;
    let conflicts: i64 = conn.query_row("SELECT COUNT(*) FROM sync_conflict WHERE NOT seen", [], |r| r.get(0))?;
    Ok(conn.query_row(
        "SELECT device, device_name, tracking, last_pushed, last_pull, url, token, last_sync_at FROM sync_state",
        [],
        |r| {
            let token: Option<String> = r.get(6)?;
            Ok(SyncState {
                device: r.get(0)?,
                device_name: r.get::<_, Option<String>>(1)?.unwrap_or_else(default_device_name),
                tracking: r.get(2)?,
                last_pushed: r.get(3)?,
                last_pull: r.get::<_, i64>(4)? as u64,
                url: r.get(5)?,
                has_token: token.as_deref().is_some_and(|t| !t.is_empty()),
                token,
                last_sync_at: r.get(7)?,
                pending,
                conflicts,
            })
        },
    )?)
}

fn default_device_name() -> String {
    match std::env::consts::OS {
        "android" => "Phone".into(),
        "linux" => "PC".into(),
        other => other.into(),
    }
}

/// Saves the server address, the token (None keeps the current one) and the device's name.
/// A new address (once this device has synced) counts as a new server.
pub fn set_settings(conn: &Connection, url: &str, token: Option<&str>, device_name: &str) -> Result<()> {
    let url = url.trim().trim_end_matches('/');
    if !url.is_empty() && !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(Error::Other(crate::i18n::tr("the address starts with https:// or http:// (for example https://sync.example.com)", "l'adresse commence par https:// ou http:// (par exemple https://sync.example.com)").into()));
    }
    let (old, synced): (Option<String>, bool) =
        conn.query_row("SELECT url, last_sync_at IS NOT NULL FROM sync_state", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    conn.execute(
        "UPDATE sync_state SET url = NULLIF(?1, ''), device_name = NULLIF(?2, ''), token = COALESCE(?3, token)",
        params![url, device_name.trim(), token.map(str::trim)],
    )?;
    // Another server: start again as on a first sync, or this device would only ask the new
    // server for changes numbered after the old server's last one. Everything is sent again (or,
    // when the new server already holds data, the person chooses Replace or Keep both).
    if synced && !url.is_empty() && old.as_deref().is_some_and(|o| o != url) {
        conn.execute("UPDATE sync_state SET last_pull = 0, last_sync_at = NULL", [])?;
        log_everything(conn)?;
    }
    Ok(())
}

/// Turns change tracking on (once a server is set: at start, and when it is saved). The first time, every existing record is
/// logged as changed, so that a first sync sends everything.
pub fn start_tracking(conn: &Connection) -> Result<()> {
    let tracking: bool = conn.query_row("SELECT tracking FROM sync_state", [], |r| r.get(0))?;
    if !tracking {
        log_everything(conn)?;
        conn.execute("UPDATE sync_state SET tracking = 1", [])?;
    }
    Ok(())
}

/// Marks every record as changed, to be sent again (first sync, or a server that lost its data).
pub fn log_everything(conn: &Connection) -> Result<()> {
    let at = now_ms();
    conn.execute_batch(&format!(
        "INSERT INTO change_log (tbl, uid, at) SELECT 'location', uid, {at} FROM location;
         INSERT INTO change_log (tbl, uid, at) SELECT 'deck_slot', uid, {at} FROM deck_slot;
         INSERT INTO change_log (tbl, uid, at) SELECT 'copy', uid, {at} FROM copy;
         INSERT INTO change_log (tbl, uid, at) SELECT 'reconciled', oracle_id, {at} FROM reconciled;
         INSERT INTO change_log (tbl, uid, at) SELECT 'proxy_entry', uid, {at} FROM proxy_entry;
         INSERT INTO change_log (tbl, uid, at) SELECT 'wish_entry', uid, {at} FROM wish_entry;
         INSERT INTO change_log (tbl, uid, at) SELECT 'profile', uid, {at} FROM profile;
         INSERT INTO change_log (tbl, uid, at) SELECT 'game', uid, {at} FROM game;"
    ))?;
    Ok(())
}

/// True when this device holds boxes or decks of its own.
pub fn has_local_data(conn: &Connection) -> Result<bool> {
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM location)", [], |r| r.get(0))?)
}

/// "Replace this device's data with the server's": empties the synced tables and forgets the
/// unsent changes, so that the next pull brings everything.
pub fn wipe_for_first_pull(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE sync_state SET applying = 1", [])?;
    tx.execute_batch(
        "DELETE FROM game; DELETE FROM profile; DELETE FROM proxy_entry; DELETE FROM wish_entry; DELETE FROM copy; DELETE FROM deck_slot; DELETE FROM deck; DELETE FROM location; DELETE FROM reconciled;
         UPDATE sync_state SET last_pushed = (SELECT COALESCE(MAX(seq), 0) FROM change_log), last_pull = 0;
         DELETE FROM change_log;",
    )?;
    tx.execute("UPDATE sync_state SET applying = 0", [])?;
    tx.commit()?;
    Ok(())
}

// ---------- Local records as wire data ----------

/// The current state of one record in the wire format; None when it no longer exists.
pub fn record(conn: &Connection, table: &str, uid: &str) -> Result<Option<Value>> {
    let v = match table {
        "location" => conn
            .query_row(
                "SELECT l.name, l.kind, l.created_at, d.notes, d.target_bracket, d.accent, d.theme
                 FROM location l LEFT JOIN deck d ON d.location_id = l.id WHERE l.uid = ?1",
                [uid],
                |r| {
                    Ok(json!({
                        "name": r.get::<_, String>(0)?,
                        "kind": r.get::<_, String>(1)?,
                        "created_at": r.get::<_, i64>(2)?,
                        "notes": r.get::<_, Option<String>>(3)?,
                        "target_bracket": r.get::<_, Option<i64>>(4)?,
                        "accent": r.get::<_, Option<i64>>(5)?,
                        "theme": r.get::<_, Option<String>>(6)?,
                    }))
                },
            )
            .optional()?,
        "copy" => conn
            .query_row(
                "SELECT c.scryfall_id, l.uid, c.qty, c.finish, c.condition, c.lang, c.is_proxy, c.purchase_price, c.added_at
                 FROM copy c JOIN location l ON l.id = c.location_id WHERE c.uid = ?1",
                [uid],
                |r| {
                    Ok(json!({
                        "scryfall_id": r.get::<_, String>(0)?,
                        "location": r.get::<_, String>(1)?,
                        "qty": r.get::<_, i64>(2)?,
                        "finish": r.get::<_, String>(3)?,
                        "condition": r.get::<_, Option<String>>(4)?,
                        "lang": r.get::<_, Option<String>>(5)?,
                        "is_proxy": r.get::<_, bool>(6)?,
                        "purchase_price": r.get::<_, Option<f64>>(7)?,
                        "added_at": r.get::<_, Option<String>>(8)?,
                    }))
                },
            )
            .optional()?,
        "deck_slot" => conn
            .query_row(
                "SELECT l.uid, s.oracle_id, s.qty, s.board, s.preferred_printing
                 FROM deck_slot s JOIN location l ON l.id = s.deck_id WHERE s.uid = ?1",
                [uid],
                |r| {
                    Ok(json!({
                        "deck": r.get::<_, String>(0)?,
                        "oracle_id": r.get::<_, String>(1)?,
                        "qty": r.get::<_, i64>(2)?,
                        "board": r.get::<_, String>(3)?,
                        "preferred_printing": r.get::<_, Option<String>>(4)?,
                    }))
                },
            )
            .optional()?,
        "reconciled" => conn
            .query_row("SELECT at FROM reconciled WHERE oracle_id = ?1", [uid], |r| {
                Ok(json!({ "at": r.get::<_, i64>(0)? }))
            })
            .optional()?,
        "wish_entry" => conn
            .query_row(
                "SELECT e.oracle_id, e.scryfall_id, e.qty, l.uid, e.added_at, e.buy_first
                 FROM wish_entry e LEFT JOIN location l ON l.id = e.deck_id WHERE e.uid = ?1",
                [uid],
                |r| {
                    Ok(json!({
                        "oracle_id": r.get::<_, String>(0)?,
                        "scryfall_id": r.get::<_, Option<String>>(1)?,
                        "qty": r.get::<_, i64>(2)?,
                        "deck": r.get::<_, Option<String>>(3)?,
                        "added_at": r.get::<_, i64>(4)?,
                        "buy_first": r.get::<_, bool>(5)?,
                    }))
                },
            )
            .optional()?,
        "profile" => conn
            .query_row("SELECT name, is_me, created_at, commanders, hidden_commanders FROM profile WHERE uid = ?1", [uid], |r| {
                Ok(json!({
                    "name": r.get::<_, String>(0)?,
                    "is_me": r.get::<_, bool>(1)?,
                    "created_at": r.get::<_, i64>(2)?,
                    "commanders": serde_json::from_str::<Value>(&r.get::<_, String>(3)?).unwrap_or_else(|_| json!([])),
                    "hidden_commanders": serde_json::from_str::<Value>(&r.get::<_, String>(4)?).unwrap_or_else(|_| json!([])),
                }))
            })
            .optional()?,
        "game" => conn
            .query_row(
                "SELECT l.uid, g.deck_name, g.result, g.players, g.opponents, g.played_at, g.turns, g.note
                 FROM game g LEFT JOIN location l ON l.id = g.deck_id WHERE g.uid = ?1",
                [uid],
                |r| {
                    let opponents: String = r.get(4)?;
                    Ok(json!({
                        "deck": r.get::<_, Option<String>>(0)?,
                        "deck_name": r.get::<_, String>(1)?,
                        "result": r.get::<_, String>(2)?,
                        "players": r.get::<_, i64>(3)?,
                        "opponents": serde_json::from_str::<Value>(&opponents).unwrap_or_else(|_| json!([])),
                        "played_at": r.get::<_, i64>(5)?,
                        "turns": r.get::<_, Option<i64>>(6)?,
                        "note": r.get::<_, String>(7)?,
                    }))
                },
            )
            .optional()?,
        "proxy_entry" => conn
            .query_row(
                "SELECT e.kind, e.scryfall_id, e.qty, e.lang, l.uid, e.selected, e.added_at
                 FROM proxy_entry e LEFT JOIN location l ON l.id = e.deck_id WHERE e.uid = ?1",
                [uid],
                |r| {
                    Ok(json!({
                        "kind": r.get::<_, String>(0)?,
                        "scryfall_id": r.get::<_, String>(1)?,
                        "qty": r.get::<_, i64>(2)?,
                        "lang": r.get::<_, String>(3)?,
                        "deck": r.get::<_, Option<String>>(4)?,
                        "selected": r.get::<_, bool>(5)?,
                        "added_at": r.get::<_, i64>(6)?,
                    }))
                },
            )
            .optional()?,
        "price_history" => {
            let mut k = uid.splitn(3, '|');
            let (oracle, pinned, day) = (k.next().unwrap_or(""), k.next().unwrap_or(""), k.next().unwrap_or("0"));
            conn.query_row(
                "SELECT eur FROM price_history WHERE oracle_id = ?1 AND pinned = ?2 AND day = ?3",
                params![oracle, pinned, day.parse::<i64>().unwrap_or(0)],
                |r| Ok(json!({ "eur": r.get::<_, f64>(0)? })),
            )
            .optional()?
        }
        other => return Err(Error::Other(format!("unknown table {other}"))),
    };
    Ok(v)
}

/// Local changes not sent yet, one per record (its latest state), and the log position they reach.
pub fn pending(conn: &Connection) -> Result<(Vec<Change>, i64)> {
    let (device, last): (String, i64) =
        conn.query_row("SELECT device, last_pushed FROM sync_state", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut st = conn.prepare(
        "SELECT tbl, uid, MAX(at), MAX(seq) FROM change_log WHERE seq > ?1 GROUP BY tbl, uid ORDER BY MAX(seq)",
    )?;
    let rows = st
        .query_map([last], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    let mut upto = last;
    for (table, uid, at, seq) in rows {
        upto = upto.max(seq);
        out.push(Change { data: record(conn, &table, &uid)?, table, uid, at, device: device.clone() });
    }
    Ok((out, upto))
}

/// After a successful push: the log up to `upto` is sent, and can go.
pub fn mark_pushed(conn: &Connection, upto: i64) -> Result<()> {
    conn.execute("UPDATE sync_state SET last_pushed = MAX(last_pushed, ?1)", [upto])?;
    conn.execute("DELETE FROM change_log WHERE seq <= ?1", [upto])?;
    Ok(())
}

/// Every record of the database, for a full backup or the first push.
pub fn all_records(conn: &Connection) -> Result<Vec<Change>> {
    let device: String = conn.query_row("SELECT device FROM sync_state", [], |r| r.get(0))?;
    let at = now_ms();
    let mut out = Vec::new();
    for (table, sql) in [
        ("location", "SELECT uid FROM location ORDER BY id"),
        ("deck_slot", "SELECT uid FROM deck_slot ORDER BY id"),
        ("copy", "SELECT uid FROM copy ORDER BY id"),
        ("reconciled", "SELECT oracle_id FROM reconciled ORDER BY oracle_id"),
        ("proxy_entry", "SELECT uid FROM proxy_entry ORDER BY id"),
        ("wish_entry", "SELECT uid FROM wish_entry ORDER BY id"),
        ("profile", "SELECT uid FROM profile ORDER BY id"),
        ("game", "SELECT uid FROM game ORDER BY id"),
        ("price_history", "SELECT oracle_id || '|' || pinned || '|' || day FROM price_history ORDER BY day, oracle_id"),
    ] {
        let uids: Vec<String> = conn
            .prepare(sql)?
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        for uid in uids {
            out.push(Change { data: record(conn, table, &uid)?, table: table.into(), uid, at, device: device.clone() });
        }
    }
    Ok(out)
}

// ---------- Applying records from elsewhere ----------

/// Printings and cards that received records need and this device does not have yet.
pub fn missing_scryfall(conn: &Connection, changes: &[Change]) -> Result<(Vec<String>, Vec<String>)> {
    let mut printings = Vec::new();
    let mut cards = Vec::new();
    let has_printing = |id: &str| -> Result<bool> {
        Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM printing WHERE scryfall_id = ?1)", [id], |r| r.get(0))?)
    };
    for c in changes {
        let Some(d) = &c.data else { continue };
        let s = |k: &str| d.get(k).and_then(Value::as_str).map(String::from);
        match c.table.as_str() {
            "copy" | "proxy_entry" => {
                if let Some(id) = s("scryfall_id")
                    && !has_printing(&id)?
                    && !printings.contains(&id)
                {
                    printings.push(id);
                }
            }
            "wish_entry" => {
                let oracle = s("oracle_id").unwrap_or_default();
                match s("scryfall_id") {
                    Some(p) if !has_printing(&p)? => {
                        if !printings.contains(&p) {
                            printings.push(p);
                        }
                    }
                    _ => {
                        let known: bool = conn.query_row(
                            "SELECT EXISTS (SELECT 1 FROM card WHERE oracle_id = ?1)",
                            [&oracle],
                            |r| r.get(0),
                        )?;
                        if !known && !cards.contains(&oracle) {
                            cards.push(oracle);
                        }
                    }
                }
            }
            "deck_slot" => {
                let oracle = s("oracle_id").unwrap_or_default();
                let known: bool =
                    conn.query_row("SELECT EXISTS (SELECT 1 FROM card WHERE oracle_id = ?1)", [&oracle], |r| r.get(0))?;
                match s("preferred_printing") {
                    Some(p) if !has_printing(&p)? => {
                        if !printings.contains(&p) {
                            printings.push(p);
                        }
                    }
                    None if !known && !cards.contains(&oracle) => cards.push(oracle),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok((printings, cards))
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct ApplyReport {
    pub applied: usize,
    /// Records that could not be applied (their card is unknown to Scryfall, or their box or
    /// deck is gone), described for the person.
    pub skipped: Vec<String>,
}

fn location_id(tx: &Transaction, uid: &str) -> Result<Option<i64>> {
    Ok(tx.query_row("SELECT id FROM location WHERE uid = ?1", [uid], |r| r.get(0)).optional()?)
}

fn apply_one(tx: &Transaction, c: &Change, report: &mut ApplyReport) -> Result<()> {
    let Some(d) = &c.data else {
        let sql = match c.table.as_str() {
            "location" => "DELETE FROM location WHERE uid = ?1",
            "copy" => "DELETE FROM copy WHERE uid = ?1",
            "deck_slot" => "DELETE FROM deck_slot WHERE uid = ?1",
            "reconciled" => "DELETE FROM reconciled WHERE oracle_id = ?1",
            "proxy_entry" => "DELETE FROM proxy_entry WHERE uid = ?1",
            "wish_entry" => "DELETE FROM wish_entry WHERE uid = ?1",
            "profile" => "DELETE FROM profile WHERE uid = ?1",
            "game" => "DELETE FROM game WHERE uid = ?1",
            "price_history" => "DELETE FROM price_history WHERE oracle_id || '|' || pinned || '|' || day = ?1",
            _ => return Ok(()),
        };
        tx.execute(sql, [&c.uid])?;
        report.applied += 1;
        return Ok(());
    };
    let s = |k: &str| d.get(k).and_then(Value::as_str).map(String::from);
    let i = |k: &str| d.get(k).and_then(Value::as_i64);
    match c.table.as_str() {
        "location" => {
            let (name, kind) = (s("name").unwrap_or_default(), s("kind").unwrap_or_else(|| "box".into()));
            if location_id(tx, &c.uid)?.is_none() {
                // The same box imported on both devices: adopt the other device's ID instead of a duplicate.
                let same: Option<i64> = tx
                    .query_row("SELECT id FROM location WHERE kind = ?1 AND name = ?2", params![kind, name], |r| r.get(0))
                    .optional()?;
                match same {
                    Some(id) => tx.execute("UPDATE location SET uid = ?1 WHERE id = ?2", params![c.uid, id])?,
                    None => tx.execute(
                        "INSERT INTO location (uid, name, kind, created_at) VALUES (?1, ?2, ?3, ?4)",
                        params![c.uid, name, kind, i("created_at").unwrap_or_else(now)],
                    )?,
                };
            }
            // A rename to a name another local box already has gets a suffix rather than failing.
            let mut final_name = name.clone();
            for n in 2.. {
                let taken: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM location WHERE kind = ?1 AND name = ?2 AND uid != ?3)",
                    params![kind, final_name, c.uid],
                    |r| r.get(0),
                )?;
                if !taken {
                    break;
                }
                final_name = format!("{name} ({n})");
            }
            tx.execute("UPDATE location SET name = ?1, kind = ?2 WHERE uid = ?3", params![final_name, kind, c.uid])?;
            if kind == "deck" {
                let id = location_id(tx, &c.uid)?.expect("just written");
                tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [id])?;
                tx.execute(
                    "UPDATE deck SET notes = ?1, target_bracket = ?2, accent = ?3, theme = ?4 WHERE location_id = ?5",
                    params![s("notes").unwrap_or_default(), i("target_bracket"), i("accent").filter(|h| (0..360).contains(h)), s("theme"), id],
                )?;
            }
        }
        "copy" => {
            let Some(loc) = location_id(tx, &s("location").unwrap_or_default())? else {
                report.skipped.push(format!("a copy whose box or deck is gone ({})", c.uid));
                return Ok(());
            };
            let sid = s("scryfall_id").unwrap_or_default();
            let known: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM printing WHERE scryfall_id = ?1)", [&sid], |r| r.get(0))?;
            if !known {
                report.skipped.push(format!("a copy of a printing Scryfall does not know ({sid})"));
                return Ok(());
            }
            tx.execute(
                "INSERT INTO copy (uid, scryfall_id, location_id, qty, finish, condition, lang, is_proxy, purchase_price, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(uid) DO UPDATE SET scryfall_id = excluded.scryfall_id, location_id = excluded.location_id,
                    qty = excluded.qty, finish = excluded.finish, condition = excluded.condition, lang = excluded.lang,
                    is_proxy = excluded.is_proxy, purchase_price = excluded.purchase_price, added_at = excluded.added_at",
                params![
                    c.uid,
                    sid,
                    loc,
                    i("qty").unwrap_or(1).max(1),
                    s("finish").unwrap_or_else(|| "normal".into()),
                    s("condition"),
                    s("lang"),
                    d.get("is_proxy").and_then(Value::as_bool).unwrap_or(false),
                    d.get("purchase_price").and_then(Value::as_f64),
                    s("added_at"),
                ],
            )?;
        }
        "deck_slot" => {
            let Some(deck) = location_id(tx, &s("deck").unwrap_or_default())? else {
                report.skipped.push(format!("a deck slot whose deck is gone ({})", c.uid));
                return Ok(());
            };
            tx.execute("INSERT OR IGNORE INTO deck (location_id) VALUES (?1)", [deck])?;
            let mut oracle = s("oracle_id").unwrap_or_default();
            let mut preferred = s("preferred_printing");
            if let Some(p) = &preferred {
                match tx.query_row("SELECT oracle_id FROM printing WHERE scryfall_id = ?1", [p], |r| r.get::<_, String>(0)).optional()? {
                    Some(o) if oracle.is_empty() => oracle = o,
                    Some(_) => {}
                    None => preferred = None,
                }
            }
            let known: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM card WHERE oracle_id = ?1)", [&oracle], |r| r.get(0))?;
            if !known {
                report.skipped.push(format!("a deck slot for a card Scryfall does not know ({oracle})"));
                return Ok(());
            }
            tx.execute(
                "INSERT INTO deck_slot (uid, deck_id, oracle_id, qty, board, preferred_printing)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(uid) DO UPDATE SET deck_id = excluded.deck_id, oracle_id = excluded.oracle_id,
                    qty = excluded.qty, board = excluded.board, preferred_printing = excluded.preferred_printing",
                params![c.uid, deck, oracle, i("qty").unwrap_or(1).max(1), s("board").unwrap_or_else(|| "main".into()), preferred],
            )?;
        }
        "wish_entry" => {
            let oracle = s("oracle_id").unwrap_or_default();
            let known: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM card WHERE oracle_id = ?1)", [&oracle], |r| r.get(0))?;
            if !known {
                report.skipped.push(format!("a wishlist entry Scryfall does not know ({oracle})"));
                return Ok(());
            }
            let pinned = match s("scryfall_id") {
                Some(p) => tx
                    .query_row("SELECT scryfall_id FROM printing WHERE scryfall_id = ?1", [&p], |r| r.get::<_, String>(0))
                    .optional()?,
                None => None,
            };
            let deck = match s("deck") {
                Some(d) => location_id(tx, &d)?,
                None => None,
            };
            tx.execute(
                "INSERT INTO wish_entry (uid, oracle_id, scryfall_id, qty, deck_id, added_at, buy_first)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(uid) DO UPDATE SET oracle_id = excluded.oracle_id, scryfall_id = excluded.scryfall_id,
                    qty = excluded.qty, deck_id = excluded.deck_id, added_at = excluded.added_at,
                    buy_first = excluded.buy_first",
                params![
                    c.uid,
                    oracle,
                    pinned,
                    i("qty").unwrap_or(1).max(1),
                    deck,
                    i("added_at").unwrap_or_else(now),
                    d.get("buy_first").and_then(Value::as_bool).unwrap_or(false),
                ],
            )?;
        }
        "proxy_entry" => {
            let sid = s("scryfall_id").unwrap_or_default();
            let known: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM printing WHERE scryfall_id = ?1)", [&sid], |r| r.get(0))?;
            if !known {
                report.skipped.push(format!("a proxy list entry Scryfall does not know ({sid})"));
                return Ok(());
            }
            let deck = match s("deck") {
                Some(d) => location_id(tx, &d)?,
                None => None,
            };
            tx.execute(
                "INSERT INTO proxy_entry (uid, kind, scryfall_id, qty, lang, deck_id, selected, added_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(uid) DO UPDATE SET kind = excluded.kind, scryfall_id = excluded.scryfall_id,
                    qty = excluded.qty, lang = excluded.lang, deck_id = excluded.deck_id,
                    selected = excluded.selected, added_at = excluded.added_at",
                params![
                    c.uid,
                    s("kind").unwrap_or_else(|| "card".into()),
                    sid,
                    i("qty").unwrap_or(1).max(1),
                    s("lang").unwrap_or_else(|| "en".into()),
                    deck,
                    d.get("selected").and_then(Value::as_bool).unwrap_or(true),
                    i("added_at").unwrap_or_else(now),
                ],
            )?;
        }
        "profile" => {
            tx.execute(
                "INSERT INTO profile (uid, name, is_me, created_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(uid) DO UPDATE SET name = excluded.name, is_me = excluded.is_me, created_at = excluded.created_at",
                params![
                    c.uid,
                    s("name").unwrap_or_default(),
                    d.get("is_me").and_then(Value::as_bool).unwrap_or(false),
                    i("created_at").unwrap_or_else(now),
                ],
            )?;
            // Sent by apps that know it (an older app's record leaves the saved commanders alone).
            if let Some(cmd) = d.get("commanders").filter(|v| v.is_array()) {
                tx.execute("UPDATE profile SET commanders = ?1 WHERE uid = ?2", params![cmd.to_string(), c.uid])?;
            }
            if let Some(h) = d.get("hidden_commanders").filter(|v| v.is_array()) {
                tx.execute("UPDATE profile SET hidden_commanders = ?1 WHERE uid = ?2", params![h.to_string(), c.uid])?;
            }
        }
        "game" => {
            let result = s("result").filter(|r| ["win", "loss", "draw"].contains(&r.as_str()));
            let Some(result) = result else {
                report.skipped.push(format!("a game with an unknown result ({})", c.uid));
                return Ok(());
            };
            let deck = match s("deck") {
                Some(d) => location_id(tx, &d)?,
                None => None,
            };
            let opponents = d.get("opponents").cloned().unwrap_or_else(|| json!([]));
            tx.execute(
                "INSERT INTO game (uid, deck_id, deck_name, result, players, opponents, played_at, turns, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(uid) DO UPDATE SET deck_id = excluded.deck_id, deck_name = excluded.deck_name,
                    result = excluded.result, players = excluded.players, opponents = excluded.opponents,
                    played_at = excluded.played_at, turns = excluded.turns, note = excluded.note",
                params![
                    c.uid,
                    deck,
                    s("deck_name").unwrap_or_default(),
                    result,
                    i("players").unwrap_or(4).clamp(2, 6),
                    opponents.to_string(),
                    i("played_at").unwrap_or_else(now),
                    i("turns"),
                    s("note").unwrap_or_default(),
                ],
            )?;
        }
        "reconciled" => {
            tx.execute(
                "INSERT INTO reconciled (oracle_id, at) VALUES (?1, ?2) ON CONFLICT(oracle_id) DO UPDATE SET at = excluded.at",
                params![c.uid, i("at").unwrap_or_else(now)],
            )?;
        }
        "price_history" => {
            let mut k = c.uid.splitn(3, '|');
            let (oracle, pinned) = (k.next().unwrap_or(""), k.next().unwrap_or(""));
            let Some(day) = k.next().and_then(|d| d.parse::<i64>().ok()) else { return Ok(()) };
            let Some(eur) = d.get("eur").and_then(Value::as_f64) else { return Ok(()) };
            tx.execute(
                "INSERT OR REPLACE INTO price_history (oracle_id, pinned, day, eur) VALUES (?1, ?2, ?3, ?4)",
                params![oracle, pinned, day, eur],
            )?;
        }
        _ => return Ok(()),
    }
    report.applied += 1;
    Ok(())
}

/// Applies records received from the server (or a backup) without logging them as local changes.
pub fn apply(conn: &mut Connection, changes: &[Change]) -> Result<ApplyReport> {
    let tx = conn.transaction()?;
    tx.execute("UPDATE sync_state SET applying = 1", [])?;
    let report = apply_tx(&tx, changes)?;
    tx.execute("UPDATE sync_state SET applying = 0", [])?;
    tx.commit()?;
    Ok(report)
}

/// Order: removals of copies and slots, then every record in table order, then removals of boxes.
fn apply_tx(tx: &Transaction, changes: &[Change]) -> Result<ApplyReport> {
    let mut report = ApplyReport::default();
    let is_delete = |c: &&Change| c.data.is_none();
    for c in changes.iter().filter(is_delete).filter(|c| c.table != "location") {
        apply_one(tx, c, &mut report)?;
    }
    for table in TABLES {
        for c in changes.iter().filter(|c| c.data.is_some() && c.table == table) {
            apply_one(tx, c, &mut report)?;
        }
    }
    for c in changes.iter().filter(is_delete).filter(|c| c.table == "location") {
        apply_one(tx, c, &mut report)?;
    }
    Ok(report)
}

fn all_uids(conn: &Connection) -> Result<Vec<(String, String)>> {
    let mut st = conn.prepare(
        "SELECT 'location', uid FROM location UNION ALL SELECT 'deck_slot', uid FROM deck_slot
         UNION ALL SELECT 'copy', uid FROM copy UNION ALL SELECT 'reconciled', oracle_id FROM reconciled
         UNION ALL SELECT 'proxy_entry', uid FROM proxy_entry UNION ALL SELECT 'wish_entry', uid FROM wish_entry
         UNION ALL SELECT 'profile', uid FROM profile UNION ALL SELECT 'game', uid FROM game
         UNION ALL SELECT 'price_history', oracle_id || '|' || pinned || '|' || day FROM price_history",
    )?;
    let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

// ---------- Full backup (every build) ----------

pub const BACKUP_FORMAT: &str = "deckbuilder-backup";

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct Backup {
    pub format: String,
    pub version: u32,
    pub exported_at: i64,
    pub records: Vec<Change>,
}

pub fn backup(conn: &Connection) -> Result<Backup> {
    Ok(Backup { format: BACKUP_FORMAT.into(), version: 1, exported_at: now(), records: all_records(conn)? })
}

pub fn read_backup(text: &str) -> Result<Backup> {
    let b: Backup = serde_json::from_str(text).map_err(|e| Error::Other(format!("{}: {e}", crate::i18n::tr("not a Khonsu backup", "pas une sauvegarde Khonsu"))))?;
    if b.format != BACKUP_FORMAT || b.version != 1 {
        return Err(Error::Other(crate::i18n::tr("not a Khonsu backup (or one from a newer version)", "pas une sauvegarde Khonsu (ou d'une version plus récente)").into()));
    }
    Ok(b)
}

/// Replaces all boxes, decks, copies and slots with the backup's. With sync on, the result is
/// sent at the next sync like any change (records not in the backup are removed everywhere).
pub fn restore(conn: &mut Connection, records: &[Change]) -> Result<ApplyReport> {
    let tx = conn.transaction()?;
    let before = all_uids(&tx)?;
    tx.execute("UPDATE sync_state SET applying = 1", [])?;
    tx.execute_batch("DELETE FROM game; DELETE FROM profile; DELETE FROM proxy_entry; DELETE FROM wish_entry; DELETE FROM copy; DELETE FROM deck_slot; DELETE FROM deck; DELETE FROM location; DELETE FROM reconciled;")?;
    let report = apply_tx(&tx, records)?;
    tx.execute("UPDATE sync_state SET applying = 0", [])?;
    let tracking: bool = tx.query_row("SELECT tracking FROM sync_state", [], |r| r.get(0))?;
    if tracking {
        let at = now_ms();
        for (table, uid) in before.into_iter().chain(all_uids(&tx)?) {
            tx.execute("INSERT INTO change_log (tbl, uid, at) VALUES (?1, ?2, ?3)", params![table, uid, at])?;
        }
    }
    tx.commit()?;
    Ok(report)
}

/// A deck as a TXT decklist the importer reads back: commander first, then the deck, then
/// `// MAYBEBOARD`. Each line names the preferred printing when there is one.
pub fn deck_txt(conn: &Connection, deck_id: i64) -> Result<(String, String)> {
    let name: String = conn.query_row("SELECT name FROM location WHERE id = ?1 AND kind = 'deck'", [deck_id], |r| r.get(0))?;
    let mut st = conn.prepare(
        "SELECT s.board, s.qty, c.name, p.set_code, p.collector_number
         FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
         LEFT JOIN printing p ON p.scryfall_id = s.preferred_printing
         WHERE s.deck_id = ?1 ORDER BY c.name",
    )?;
    let rows = st
        .query_map([deck_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let line = |(_, qty, name, set, num): &(String, i64, String, Option<String>, Option<String>)| match (set, num) {
        (Some(set), Some(num)) => format!("{qty} {name} ({}) {num}\n", set.to_uppercase()),
        _ => format!("{qty} {name}\n"),
    };
    let mut out = String::new();
    for (board, title) in [("commander", "// COMMANDER"), ("main", "// MAINBOARD"), ("maybe", "// MAYBEBOARD")] {
        let part: String = rows.iter().filter(|r| r.0 == board).map(line).collect();
        if !part.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(title);
            out.push('\n');
            out.push_str(&part);
        }
    }
    Ok((name, out))
}

pub fn set_last_pull(conn: &Connection, seq: u64) -> Result<()> {
    conn.execute("UPDATE sync_state SET last_pull = ?1, last_sync_at = ?2", params![seq as i64, now()])?;
    Ok(())
}

// ---------- Conflicts ----------

/// "the copy of Sol Ring in box Red", "deck Ratadrabik", … for conflict messages.
pub fn describe(conn: &Connection, c: &Change) -> String {
    let d = c.data.clone().unwrap_or(Value::Null);
    let s = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let card_of_printing = |id: &str| -> String {
        conn.query_row(
            "SELECT c.name FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "a card".into())
    };
    let loc_name = |uid: &str| -> String {
        conn.query_row("SELECT kind || ' ' || name FROM location WHERE uid = ?1", [uid], |r| r.get(0))
            .unwrap_or_else(|_| "another place".into())
    };
    match c.table.as_str() {
        "location" if c.data.is_some() => format!("{} {}", s("kind"), s("name")),
        "location" => "a box or deck".into(),
        "copy" if c.data.is_some() => format!("a copy of {} in {}", card_of_printing(&s("scryfall_id")), loc_name(&s("location"))),
        "deck_slot" if c.data.is_some() => {
            let name: String = conn
                .query_row("SELECT name FROM card WHERE oracle_id = ?1", [s("oracle_id")], |r| r.get(0))
                .unwrap_or_else(|_| "a card".into());
            format!("{name} in the list of {}", loc_name(&s("deck")))
        }
        "reconciled" => {
            let name: String =
                conn.query_row("SELECT name FROM card WHERE oracle_id = ?1", [&c.uid], |r| r.get(0)).unwrap_or_else(|_| "a card".into());
            format!("how {name} is shared between decks")
        }
        "proxy_entry" if c.data.is_some() => format!("{} in the proxy list", card_of_printing(&s("scryfall_id"))),
        "wish_entry" if c.data.is_some() => {
            let name: String = conn
                .query_row("SELECT name FROM card WHERE oracle_id = ?1", [s("oracle_id")], |r| r.get(0))
                .unwrap_or_else(|_| "a card".into());
            format!("{name} in the wishlist")
        }
        "profile" if c.data.is_some() => format!("the profile {}", s("name")),
        "profile" => "a removed profile".into(),
        "game" if c.data.is_some() => format!("a game with {}", if s("deck_name").is_empty() { "a deck".into() } else { s("deck_name") }),
        "game" => "a removed game".into(),
        _ => "a removed card".into(),
    }
}

pub fn add_conflict(conn: &Connection, summary: &str) -> Result<()> {
    conn.execute("INSERT INTO sync_conflict (at, summary) VALUES (?1, ?2)", params![now(), summary])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct Conflict {
    pub id: i64,
    pub at: i64,
    pub summary: String,
    pub seen: bool,
}

pub fn conflicts(conn: &Connection) -> Result<Vec<Conflict>> {
    let mut st = conn.prepare("SELECT id, at, summary, seen FROM sync_conflict ORDER BY id DESC LIMIT 100")?;
    let list = st
        .query_map([], |r| Ok(Conflict { id: r.get(0)?, at: r.get(1)?, summary: r.get(2)?, seen: r.get(3)? }))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(list)
}

pub fn mark_conflicts_seen(conn: &Connection) -> Result<()> {
    conn.execute("UPDATE sync_conflict SET seen = 1", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::decks;
    use crate::import::{Board, CsvRow, DeckLine};
    use crate::library;
    use deckbuilder_sync::{Outcome, PushRequest, Store, PROTOCOL};

    /// A device: its own database with the same Scryfall data (which never syncs).
    fn device() -> Connection {
        let conn = db::open_in_memory().unwrap();
        for (oracle, name, printing) in [("o-sol", "Sol Ring", "p-sol"), ("o-sheo", "Sheoldred, Whispering One", "p-sheo")] {
            conn.execute(
                "INSERT INTO card (oracle_id, name, layout, cmc, type_line, colors, color_identity, produced_mana,
                    keywords, game_changer, faces, tokens, updated_at)
                 VALUES (?1, ?2, 'normal', 1, 'Artifact', '', '', '', '[]', 0, '[]', '[]', 0)",
                params![oracle, name],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
                 VALUES (?1, ?2, 'S', 'S', '1', 'rare', 'en', '{}', 0)",
                params![printing, oracle],
            )
            .unwrap();
        }
        conn
    }

    fn csv(id: &str, qty: i64) -> CsvRow {
        CsvRow {
            line: 0,
            name: String::new(),
            scryfall_id: id.into(),
            qty,
            finish: "normal".into(),
            condition: None,
            lang: None,
            is_proxy: false,
            purchase_price: None,
            added_at: None,
        }
    }

    /// One sync of a device against the server, as the app does it: push, then pull.
    fn sync(conn: &mut Connection, server: &mut Store, name: &str) -> Vec<Outcome> {
        let st = state(conn).unwrap();
        let (changes, upto) = pending(conn).unwrap();
        let resp = server.push(&PushRequest {
            protocol: PROTOCOL,
            device: st.device.clone(),
            device_name: name.into(),
            last_pull: st.last_pull,
            changes,
        });
        mark_pushed(conn, upto).unwrap();
        let winners: Vec<Change> = resp
            .results
            .iter()
            .filter_map(|r| match &r.outcome {
                Outcome::Rejected { winner, .. } => Some(winner.clone()),
                _ => None,
            })
            .collect();
        apply(conn, &winners).unwrap();
        let pulled = server.pull(st.last_pull, &st.device);
        let recs: Vec<Change> = pulled.records.into_iter().map(|s| s.change).collect();
        let report = apply(conn, &recs).unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        set_last_pull(conn, pulled.seq).unwrap();
        resp.results.into_iter().map(|r| r.outcome).collect()
    }

    /// Everything a device holds, comparable between devices.
    fn snapshot(conn: &Connection) -> Vec<(String, String, Option<Value>)> {
        let mut v: Vec<_> = all_records(conn).unwrap().into_iter().map(|c| (c.table, c.uid, c.data)).collect();
        v.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        v
    }

    #[test]
    fn price_history_travels() {
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();
        start_tracking(&phone).unwrap();
        start_tracking(&pc).unwrap();
        phone
            .execute("INSERT INTO price_history (oracle_id, pinned, day, eur) VALUES ('o-sol', '', 20000, 1.5), ('o-sol', 'p-sol', 20000, 2.0)", [])
            .unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        let rows = |c: &Connection| -> Vec<(String, String, i64, f64)> {
            c.prepare("SELECT oracle_id, pinned, day, eur FROM price_history ORDER BY pinned")
                .unwrap()
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .collect::<std::result::Result<_, _>>()
                .unwrap()
        };
        assert_eq!(rows(&pc), rows(&phone));
        assert_eq!(rows(&pc).len(), 2);
        // A day forgotten (older than 90 days) goes on the other device too.
        pc.execute("DELETE FROM price_history WHERE pinned = 'p-sol'", []).unwrap();
        sync(&mut pc, &mut server, "PC");
        sync(&mut phone, &mut server, "Phone");
        assert_eq!(rows(&phone).len(), 1);
    }

    #[test]
    fn profiles_games_accent_and_buy_first_travel() {
        use crate::games::{self, GameInput, Opponent};
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();
        start_tracking(&phone).unwrap();
        start_tracking(&pc).unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");

        let line = DeckLine { line: 1, qty: 1, name: "Sheoldred".into(), set: None, collector_number: None, finish: "normal".into(), board: Board::Commander };
        let deck = library::replace_deck(&mut phone, "Rata", &[(line, "p-sheo".into())]).unwrap();
        crate::decks::set_accent(&phone, deck, Some(300)).unwrap();
        crate::wishlist::add(&phone, "o-sol", 1, None, None).unwrap();
        let wish: i64 = phone.query_row("SELECT id FROM wish_entry", [], |r| r.get(0)).unwrap();
        crate::wishlist::set_buy_first(&phone, &[wish], true).unwrap();
        games::save_profile(&phone, None, "Warren", true).unwrap();
        let tom = games::save_profile(&phone, None, "Tom", false).unwrap();
        let tom_uid: String = phone.query_row("SELECT uid FROM profile WHERE id = ?1", [tom], |r| r.get(0)).unwrap();
        let opp = Opponent { profile: Some(tom_uid), name: "Tom".into(), commanders: vec!["o-sheo".into()], winner: true };
        games::save_game(
            &phone,
            &GameInput { id: None, deck_id: Some(deck), result: "loss".into(), players: 3, opponents: vec![opp], played_at: 1000, turns: Some(9), note: "Close".into() },
        )
        .unwrap();

        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        assert_eq!(snapshot(&pc), snapshot(&phone));
        let g = &games::games(&pc).unwrap()[0];
        assert_eq!((g.deck_name.as_str(), g.result.as_str(), g.turns), ("Rata", "loss", Some(9)));
        assert_eq!((g.opponents[0].name.as_str(), g.opponents[0].winner), ("Tom", true));
        let pc_deck: i64 = pc.query_row("SELECT id FROM location WHERE name = 'Rata'", [], |r| r.get(0)).unwrap();
        assert_eq!(crate::decks::deck_view(&pc, pc_deck).unwrap().accent, Some(300));
        assert!(crate::wishlist::list(&pc).unwrap()[0].buy_first);

        // A profile renamed on the PC, and a game deleted there, reach the phone.
        let pc_tom: i64 = pc.query_row("SELECT id FROM profile WHERE name = 'Tom'", [], |r| r.get(0)).unwrap();
        games::save_profile(&pc, Some(pc_tom), "Thomas", false).unwrap();
        let pc_game = games::games(&pc).unwrap()[0].id;
        games::delete_game(&pc, pc_game).unwrap();
        sync(&mut pc, &mut server, "PC");
        sync(&mut phone, &mut server, "Phone");
        assert_eq!(snapshot(&pc), snapshot(&phone));
        assert!(games::games(&phone).unwrap().is_empty());
        assert!(games::profiles(&phone).unwrap().iter().any(|p| p.name == "Thomas"));
    }

    #[test]
    fn printing_chosen_in_a_deck_travels() {
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();
        start_tracking(&phone).unwrap();
        start_tracking(&pc).unwrap();
        let line = DeckLine { line: 1, qty: 1, name: "Sheoldred".into(), set: None, collector_number: None, finish: "normal".into(), board: Board::Commander };
        let deck = library::replace_deck(&mut phone, "Rata", &[(line, "p-sheo".into())]).unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");

        // An older printing chosen on the phone (fetched from Scryfall there; the PC has never seen it).
        phone
            .execute(
                "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
                 VALUES ('p-sheo-old', 'o-sheo', 'NPH', 'New Phyrexia', '73', 'mythic', 'en', '{}', 0)",
                [],
            )
            .unwrap();
        let slot: i64 = phone.query_row("SELECT id FROM deck_slot", [], |r| r.get(0)).unwrap();
        decks::set_slot_printing(&phone, deck, slot, Some("p-sheo-old")).unwrap();
        let (changes, _) = pending(&phone).unwrap();
        // The PC is told which printing to fetch before applying the record.
        assert_eq!(missing_scryfall(&pc, &changes).unwrap().0, vec!["p-sheo-old".to_string()]);
        pc.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, raw, updated_at)
             VALUES ('p-sheo-old', 'o-sheo', 'NPH', 'New Phyrexia', '73', 'mythic', 'en', '{}', 0)",
            [],
        )
        .unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        let chosen: Option<String> = pc.query_row("SELECT preferred_printing FROM deck_slot", [], |r| r.get(0)).unwrap();
        assert_eq!(chosen.as_deref(), Some("p-sheo-old"));
    }

    #[test]
    fn two_devices_end_up_the_same() {
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();

        // The phone has the imports; sync is switched on afterwards (first start of a sync build).
        let (red, _) = library::replace_box(&mut phone, "Red", &[csv("p-sol", 2)]).unwrap();
        let line = DeckLine {
            line: 1,
            qty: 1,
            name: "Sheoldred".into(),
            set: None,
            collector_number: None,
            finish: "normal".into(),
            board: Board::Commander,
        };
        let rata = library::replace_deck(&mut phone, "Ratadrabik", &[(line, "p-sheo".into())]).unwrap();
        start_tracking(&phone).unwrap();
        start_tracking(&pc).unwrap();
        assert_eq!(state(&phone).unwrap().pending, 5, "box Red, deck Ratadrabik, its slot, two copy rows");

        sync(&mut phone, &mut server, "Phone");
        assert_eq!(state(&phone).unwrap().pending, 0);
        sync(&mut pc, &mut server, "PC");
        assert_eq!(snapshot(&pc), snapshot(&phone));

        // The PC moves a Sol Ring into the deck; the phone sorts out Sheoldred. Both sync.
        let copy: i64 = pc.query_row("SELECT id FROM copy WHERE scryfall_id = 'p-sol'", [], |r| r.get(0)).unwrap();
        let pc_rata: i64 = pc.query_row("SELECT id FROM location WHERE name = 'Ratadrabik'", [], |r| r.get(0)).unwrap();
        decks::move_copy(&mut pc, copy, pc_rata).unwrap();
        phone.execute("INSERT INTO reconciled (oracle_id, at) VALUES ('o-sheo', 1)", []).unwrap();
        sync(&mut pc, &mut server, "PC");
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        assert_eq!(snapshot(&pc), snapshot(&phone));
        let in_deck: i64 = phone
            .query_row("SELECT SUM(qty) FROM copy WHERE location_id = ?1 AND scryfall_id = 'p-sol'", [rata], |r| r.get(0))
            .unwrap();
        assert_eq!(in_deck, 1, "the move made on the PC reached the phone");

        // Deleting a box on one device removes it (and its copies) on the other.
        library::delete_location(&phone, red).unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        assert_eq!(snapshot(&pc), snapshot(&phone));
        assert!(!has_box(&pc, "Red"));

        // The wishlist and deck notes travel too: a wish for the deck, pinned to a printing.
        crate::wishlist::add(&phone, "o-sol", 2, Some(rata), Some("p-sol")).unwrap();
        decks::set_deck_notes(&phone, rata, "## Plan").unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");
        assert_eq!(snapshot(&pc), snapshot(&phone));
        let w = crate::wishlist::list(&pc).unwrap();
        assert_eq!((w.len(), w[0].qty, w[0].pinned, w[0].deck_name.as_deref()), (1, 2, true, Some("Ratadrabik")));
        let pc_rata: i64 = pc.query_row("SELECT id FROM location WHERE name = 'Ratadrabik'", [], |r| r.get(0)).unwrap();
        assert_eq!(decks::deck_notes(&pc, pc_rata).unwrap(), "## Plan");
        crate::wishlist::remove(&pc, &[w[0].id]).unwrap();
        sync(&mut pc, &mut server, "PC");
        sync(&mut phone, &mut server, "Phone");
        assert!(crate::wishlist::list(&phone).unwrap().is_empty());
    }

    fn has_box(conn: &Connection, name: &str) -> bool {
        conn.query_row("SELECT EXISTS (SELECT 1 FROM location WHERE name = ?1)", [name], |r| r.get(0)).unwrap()
    }

    #[test]
    fn same_record_changed_on_both_devices() {
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();
        library::replace_box(&mut phone, "Red", &[csv("p-sol", 2)]).unwrap();
        start_tracking(&phone).unwrap();
        start_tracking(&pc).unwrap();
        sync(&mut phone, &mut server, "Phone");
        sync(&mut pc, &mut server, "PC");

        // Both change the quantity of the same row, offline; the PC syncs first, the phone later.
        pc.execute("UPDATE copy SET qty = 5", []).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
        phone.execute("UPDATE copy SET qty = 9", []).unwrap();
        assert_eq!(sync(&mut pc, &mut server, "PC"), vec![Outcome::Accepted]);
        let out = sync(&mut phone, &mut server, "Phone");
        assert!(matches!(&out[0], Outcome::Replaced { by_device, .. } if by_device == "PC"), "{out:?}");
        sync(&mut pc, &mut server, "PC");
        let qty = |c: &Connection| -> i64 { c.query_row("SELECT qty FROM copy", [], |r| r.get(0)).unwrap() };
        assert_eq!((qty(&pc), qty(&phone)), (9, 9), "the later change wins on both");
    }

    #[test]
    fn same_box_imported_on_both_devices_is_merged() {
        let mut server = Store::new();
        let mut phone = device();
        let mut pc = device();
        library::replace_box(&mut phone, "Red", &[csv("p-sol", 1)]).unwrap();
        library::replace_box(&mut pc, "Red", &[]).unwrap();
        start_tracking(&phone).unwrap();
        sync(&mut phone, &mut server, "Phone");
        // The PC pulls without pushing first (as after "replace with the server's data" or no data).
        let st = state(&pc).unwrap();
        let recs: Vec<Change> = server.pull(0, &st.device).records.into_iter().map(|s| s.change).collect();
        apply(&mut pc, &recs).unwrap();
        let boxes: i64 = pc.query_row("SELECT COUNT(*) FROM location", [], |r| r.get(0)).unwrap();
        assert_eq!(boxes, 1, "one box Red, not two");
        let qty: i64 = pc.query_row("SELECT SUM(qty) FROM copy", [], |r| r.get(0)).unwrap();
        assert_eq!(qty, 1);
        assert!(pending(&pc).unwrap().0.is_empty(), "applied records are not sent back");
    }

    #[test]
    fn wipe_and_settings() {
        let mut pc = device();
        library::replace_box(&mut pc, "Old", &[csv("p-sol", 1)]).unwrap();
        start_tracking(&pc).unwrap();
        assert!(has_local_data(&pc).unwrap());
        wipe_for_first_pull(&mut pc).unwrap();
        assert!(!has_local_data(&pc).unwrap());
        assert_eq!(state(&pc).unwrap().pending, 0, "nothing of the old data will be sent");

        set_settings(&pc, "http://10.0.0.2:8787/", Some("secret"), "PC").unwrap();
        let st = state(&pc).unwrap();
        assert_eq!((st.url.as_deref(), st.has_token), (Some("http://10.0.0.2:8787"), true));
        set_settings(&pc, "http://10.0.0.2:8787", None, "PC").unwrap();
        assert!(state(&pc).unwrap().has_token, "None keeps the token");
        assert!(set_settings(&pc, "10.0.0.2", None, "PC").is_err());
        let json = serde_json::to_string(&st).unwrap();
        assert!(!json.contains("secret"), "the token never goes to the interface");

        // Synced with this server, everything sent: the same address changes nothing...
        library::replace_box(&mut pc, "New", &[csv("p-sol", 1)]).unwrap();
        let (_, upto) = pending(&pc).unwrap();
        mark_pushed(&pc, upto).unwrap();
        pc.execute("UPDATE sync_state SET last_pull = 7, last_sync_at = 1", []).unwrap();
        set_settings(&pc, "http://10.0.0.2:8787/", None, "PC").unwrap();
        let st = state(&pc).unwrap();
        assert_eq!((st.last_pull, st.last_sync_at.is_some(), st.pending), (7, true, 0));
        // ...another server starts again: a first sync that sends everything.
        set_settings(&pc, "https://sync.example.com", None, "PC").unwrap();
        let st = state(&pc).unwrap();
        assert_eq!((st.last_pull, st.last_sync_at), (0, None));
        assert!(st.pending > 0, "everything is sent to the new server");
    }

    #[test]
    fn backup_restore_and_decklist() {
        let mut phone = device();
        library::replace_box(&mut phone, "Red", &[csv("p-sol", 2)]).unwrap();
        let line = DeckLine {
            line: 1,
            qty: 1,
            name: "Sheoldred".into(),
            set: None,
            collector_number: None,
            finish: "normal".into(),
            board: Board::Commander,
        };
        let deck = library::replace_deck(&mut phone, "Rata", &[(line, "p-sheo".into())]).unwrap();
        let text = serde_json::to_string(&backup(&phone).unwrap()).unwrap();
        let (_, txt) = deck_txt(&phone, deck).unwrap();
        assert_eq!(txt, "// COMMANDER\n1 Sheoldred, Whispering One (S) 1\n");
        let parsed = crate::import::parse_deck(&txt);
        assert_eq!((parsed.lines.len(), parsed.lines[0].board), (1, Board::Commander));

        // Restoring on a device with other data, sync on: same content, and the old records
        // will be removed elsewhere too.
        let mut pc = device();
        library::replace_box(&mut pc, "Old", &[csv("p-sheo", 1)]).unwrap();
        start_tracking(&pc).unwrap();
        let (_, upto) = pending(&pc).unwrap();
        mark_pushed(&pc, upto).unwrap();
        let report = restore(&mut pc, &read_backup(&text).unwrap().records).unwrap();
        assert!(report.skipped.is_empty());
        assert_eq!(snapshot(&pc), snapshot(&phone));
        let (changes, _) = pending(&pc).unwrap();
        assert_eq!(changes.iter().filter(|c| c.data.is_none()).count(), 2, "box Old and its copy go");
        assert!(read_backup("{}").is_err());
    }
}
