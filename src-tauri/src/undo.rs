//! Undo for the last actions (removing a card, moving a copy, deleting a deck…).
//!
//! While an undoable action runs, temporary triggers write down, for every row it inserts, changes or
//! deletes, the SQL statement that puts it back (SQLite's classic undo log). Undo runs those statements
//! newest first. Undo is an ordinary change for sync: the sync triggers record it like any other edit.
//!
//! Everything lives in the connection's TEMP schema (log and triggers), created at start-up from each
//! table's current columns, so later migrations need nothing here and nothing is kept across restarts.

use crate::i18n::{tr};
use crate::db::now;
use crate::error::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// Tables an action can change and Undo restores.
const TABLES: [&str; 9] = ["location", "copy", "deck", "deck_slot", "reconciled", "proxy_entry", "wish_entry", "profile", "game"];
/// Steps kept (older ones are forgotten).
const KEEP: i64 = 20;
/// An Undo is offered this long after the action (seconds).
pub const OFFER_FOR: i64 = 60;

pub fn install(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS undo_step (id INTEGER PRIMARY KEY, label TEXT NOT NULL, at INTEGER NOT NULL);
         CREATE TEMP TABLE IF NOT EXISTS undo_log (seq INTEGER PRIMARY KEY, step INTEGER NOT NULL, sql TEXT NOT NULL);
         CREATE TEMP TABLE IF NOT EXISTS undo_state (id INTEGER PRIMARY KEY CHECK (id = 1), step INTEGER);
         INSERT OR IGNORE INTO undo_state (id, step) VALUES (1, NULL);",
    )?;
    for t in TABLES {
        let cols: Vec<String> = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{t}')"))?
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<_, _>>()?;
        let when = "WHEN (SELECT step FROM temp.undo_state) IS NOT NULL";
        let log = |sql: String| format!("INSERT INTO temp.undo_log (step, sql) VALUES ((SELECT step FROM temp.undo_state), {sql});");
        let sets = cols.iter().map(|c| format!("'\"{c}\" = ' || quote(old.\"{c}\")")).collect::<Vec<_>>().join(" || ', ' || ");
        let names = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let values = cols.iter().map(|c| format!("quote(old.\"{c}\")")).collect::<Vec<_>>().join(" || ', ' || ");
        conn.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS temp.undo_{t}_i;
             DROP TRIGGER IF EXISTS temp.undo_{t}_u;
             DROP TRIGGER IF EXISTS temp.undo_{t}_d;
             CREATE TEMP TRIGGER undo_{t}_i AFTER INSERT ON main.{t} {when} BEGIN {ins} END;
             CREATE TEMP TRIGGER undo_{t}_u AFTER UPDATE ON main.{t} {when} BEGIN {upd} END;
             CREATE TEMP TRIGGER undo_{t}_d AFTER DELETE ON main.{t} {when} BEGIN {del} END;",
            ins = log(format!("'DELETE FROM main.{t} WHERE rowid = ' || new.rowid")),
            upd = log(format!("'UPDATE main.{t} SET ' || {sets} || ' WHERE rowid = ' || old.rowid")),
            del = log(format!("'INSERT INTO main.{t} (rowid, {names}) VALUES (' || old.rowid || ', ' || {values} || ')'")),
        ))?;
    }
    Ok(())
}

/// Runs an action as one undoable step called `label` ("Card removed from Ratadrabik").
pub fn step<T>(conn: &mut Connection, label: &str, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
    conn.execute("INSERT INTO temp.undo_step (label, at) VALUES (?1, ?2)", params![label, now()])?;
    let id = conn.last_insert_rowid();
    conn.execute("UPDATE temp.undo_state SET step = ?1", [id])?;
    let out = f(conn);
    conn.execute("UPDATE temp.undo_state SET step = NULL", [])?;
    let changed: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM temp.undo_log WHERE step = ?1)", [id], |r| r.get(0))?;
    if out.is_err() || !changed {
        // Failed (its transaction rolled back) or changed nothing: nothing to undo.
        conn.execute("DELETE FROM temp.undo_log WHERE step = ?1", [id])?;
        conn.execute("DELETE FROM temp.undo_step WHERE id = ?1", [id])?;
    }
    conn.execute("DELETE FROM temp.undo_log WHERE step <= ?1", [id - KEEP])?;
    conn.execute("DELETE FROM temp.undo_step WHERE id <= ?1", [id - KEEP])?;
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct Offer {
    pub id: i64,
    pub label: String,
}

/// The latest step, if recent enough to offer an Undo.
pub fn offer(conn: &Connection) -> Result<Option<Offer>> {
    Ok(conn
        .query_row("SELECT id, label, at FROM temp.undo_step ORDER BY id DESC LIMIT 1", [], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })
        .optional()?
        .filter(|(_, _, at)| now() - at <= OFFER_FOR)
        .map(|(id, label, _)| Offer { id, label }))
}

/// Undoes step `id`, which must still be the latest (a later action may have changed the same rows).
pub fn undo(conn: &mut Connection, id: i64) -> Result<String> {
    let latest: Option<(i64, String)> = conn
        .query_row("SELECT id, label FROM temp.undo_step ORDER BY id DESC LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    let label = match latest {
        Some((l, label)) if l == id => label,
        _ => return Err(Error::Other(tr("too late to undo: something else changed since", "trop tard pour annuler : autre chose a changé depuis").into())),
    };
    let tx = conn.transaction()?;
    let sqls: Vec<String> = tx
        .prepare("SELECT sql FROM temp.undo_log WHERE step = ?1 ORDER BY seq DESC")?
        .query_map([id], |r| r.get(0))?
        .collect::<std::result::Result<_, _>>()?;
    // Foreign keys are checked at the end: rows come back in reverse order, children may come first.
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    for sql in &sqls {
        tx.execute_batch(sql)?;
    }
    tx.execute("DELETE FROM temp.undo_log WHERE step = ?1", [id])?;
    tx.execute("DELETE FROM temp.undo_step WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(label)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn undo_restores_inserts_updates_and_deletes() {
        let mut conn = db::open_in_memory().unwrap();
        let count = |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM location", [], |r| r.get(0)).unwrap() };
        conn.execute("INSERT INTO location (kind, name, created_at) VALUES ('box', 'Blanc', 0)", []).unwrap();
        let before: String = conn.query_row("SELECT uid FROM location", [], |r| r.get(0)).unwrap();

        // Rename, add one, delete the first: one step.
        step(&mut conn, "Many changes", |c| {
            c.execute("UPDATE location SET name = 'Noir' WHERE name = 'Blanc'", [])?;
            c.execute("INSERT INTO location (kind, name, created_at) VALUES ('box', 'Rouge', 0)", [])?;
            c.execute("DELETE FROM location WHERE name = 'Noir'", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(count(&conn), 1);
        let o = offer(&conn).unwrap().unwrap();
        assert_eq!(o.label, "Many changes");
        undo(&mut conn, o.id).unwrap();

        let (name, uid): (String, String) = conn.query_row("SELECT name, uid FROM location", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((count(&conn), name.as_str(), uid), (1, "Blanc", before), "same row back, same uid");
        assert!(offer(&conn).unwrap().is_none());

        // Changes made outside a step are not recorded; a step that changes nothing is not offered.
        conn.execute("UPDATE location SET name = 'Vert'", []).unwrap();
        step(&mut conn, "Nothing", |_| Ok(())).unwrap();
        assert!(offer(&conn).unwrap().is_none());
    }

    #[test]
    fn only_the_latest_step_can_be_undone() {
        let mut conn = db::open_in_memory().unwrap();
        step(&mut conn, "A", |c| Ok(c.execute("INSERT INTO location (kind, name, created_at) VALUES ('box', 'A', 0)", []).map(|_| ())?)).unwrap();
        let a = offer(&conn).unwrap().unwrap().id;
        step(&mut conn, "B", |c| Ok(c.execute("INSERT INTO location (kind, name, created_at) VALUES ('box', 'B', 0)", []).map(|_| ())?)).unwrap();
        assert!(undo(&mut conn, a).is_err());
    }
}
