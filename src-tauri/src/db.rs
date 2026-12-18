//! The SQLite database: opening, schema migrations, and storing Scryfall data.
//!
//! Schema changes are numbered migrations; SQLite's `user_version` records the last one applied,
//! so an older database is upgraded in place when a new app version opens it.

use crate::error::Result;
use crate::scryfall::model::{CardRow, FaceImages, PrintingRow, ScryCard};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub(crate) const MIGRATIONS: &[&str] = &[
    // 1: Scryfall data.
    r#"
    CREATE TABLE card (
        oracle_id          TEXT PRIMARY KEY,
        name               TEXT NOT NULL,
        layout             TEXT NOT NULL,
        mana_cost          TEXT,
        cmc                REAL NOT NULL,
        type_line          TEXT NOT NULL,
        oracle_text        TEXT,
        colors             TEXT NOT NULL,       -- e.g. 'WB', '' = colourless
        color_identity     TEXT NOT NULL,
        produced_mana      TEXT NOT NULL,
        keywords           TEXT NOT NULL,       -- JSON array
        game_changer       INTEGER NOT NULL,
        commander_legality TEXT,
        faces              TEXT NOT NULL,       -- JSON array
        tokens             TEXT NOT NULL,       -- JSON array
        power              TEXT,
        toughness          TEXT,
        loyalty            TEXT,
        updated_at         INTEGER NOT NULL     -- Unix time
    );
    CREATE INDEX card_name ON card(name);

    CREATE TABLE printing (
        scryfall_id      TEXT PRIMARY KEY,
        oracle_id        TEXT NOT NULL REFERENCES card(oracle_id),
        set_code         TEXT NOT NULL,
        set_name         TEXT NOT NULL,
        collector_number TEXT NOT NULL,
        rarity           TEXT NOT NULL,
        lang             TEXT NOT NULL,
        artist           TEXT,
        printed_name     TEXT,
        img_small TEXT, img_normal TEXT, img_large TEXT, img_png TEXT, img_art_crop TEXT,
        back_small TEXT, back_normal TEXT, back_large TEXT, back_png TEXT, back_art_crop TEXT,
        price_eur        REAL,
        price_eur_foil   REAL,
        raw              TEXT NOT NULL,         -- Scryfall's full JSON
        updated_at       INTEGER NOT NULL
    );
    CREATE INDEX printing_oracle ON printing(oracle_id);
    CREATE INDEX printing_set_number ON printing(set_code, collector_number);
    "#,
    // 2: storage boxes, decks and physical copies.
    r#"
    CREATE TABLE location (
        id         INTEGER PRIMARY KEY,
        name       TEXT NOT NULL,
        kind       TEXT NOT NULL CHECK (kind IN ('box', 'deck')),
        created_at INTEGER NOT NULL,
        UNIQUE (kind, name)
    );

    -- Physical cards (and proxies): where each one is.
    CREATE TABLE copy (
        id             INTEGER PRIMARY KEY,
        scryfall_id    TEXT NOT NULL REFERENCES printing(scryfall_id),
        location_id    INTEGER NOT NULL REFERENCES location(id) ON DELETE CASCADE,
        qty            INTEGER NOT NULL CHECK (qty > 0),
        finish         TEXT NOT NULL DEFAULT 'normal',   -- normal, foil, etched
        condition      TEXT,
        lang           TEXT,
        is_proxy       INTEGER NOT NULL DEFAULT 0,
        purchase_price REAL,
        added_at       TEXT
    );
    CREATE INDEX copy_location ON copy(location_id);
    CREATE INDEX copy_printing ON copy(scryfall_id);

    CREATE TABLE deck (
        location_id    INTEGER PRIMARY KEY REFERENCES location(id) ON DELETE CASCADE,
        notes          TEXT NOT NULL DEFAULT '',
        target_bracket INTEGER
    );

    -- What a decklist asks for (whether or not a copy is physically there).
    CREATE TABLE deck_slot (
        id                 INTEGER PRIMARY KEY,
        deck_id            INTEGER NOT NULL REFERENCES deck(location_id) ON DELETE CASCADE,
        oracle_id          TEXT NOT NULL REFERENCES card(oracle_id),
        qty                INTEGER NOT NULL CHECK (qty > 0),
        board              TEXT NOT NULL DEFAULT 'main',  -- commander, main, maybe
        preferred_printing TEXT REFERENCES printing(scryfall_id)
    );
    CREATE INDEX deck_slot_deck ON deck_slot(deck_id);
    CREATE INDEX deck_slot_card ON deck_slot(oracle_id);

    -- Cards shared between decks that Warren has already sorted out.
    CREATE TABLE reconciled (
        oracle_id TEXT PRIMARY KEY,
        at        INTEGER NOT NULL
    );
    "#,
    // 3: repair. Before this version, a card moved by hand into a deck whose list did not name it
    // was put in the deck but not listed, so the deck did not show it. List those cards (main board).
    r#"
    INSERT INTO deck_slot (deck_id, oracle_id, qty, board, preferred_printing)
    SELECT d.location_id, p.oracle_id, SUM(cp.qty), 'main', MIN(cp.scryfall_id)
    FROM copy cp
    JOIN printing p ON p.scryfall_id = cp.scryfall_id
    JOIN deck d ON d.location_id = cp.location_id
    WHERE NOT EXISTS (SELECT 1 FROM deck_slot s WHERE s.deck_id = d.location_id AND s.oracle_id = p.oracle_id)
    GROUP BY d.location_id, p.oracle_id;
    "#,
    // 4: card lists downloaded from Scryfall searches (commander, mass-land-denial, extra-turn),
    // and when each cached thing was last refreshed.
    r#"
    CREATE TABLE card_tag (
        tag       TEXT NOT NULL,
        oracle_id TEXT NOT NULL,
        PRIMARY KEY (tag, oracle_id)
    );
    CREATE TABLE cache_meta (
        key        TEXT PRIMARY KEY,
        updated_at INTEGER NOT NULL
    );
    "#,
    // 5: sync. Permanent IDs shared by every device, a log of local changes, and the sync state.
    // The triggers only log while `tracking` is on (sync builds) and not while applying changes
    // received from the server (`applying`), so received changes are not sent back.
    r#"
    ALTER TABLE location ADD COLUMN uid TEXT;
    ALTER TABLE copy ADD COLUMN uid TEXT;
    ALTER TABLE deck_slot ADD COLUMN uid TEXT;
    UPDATE location SET uid = lower(hex(randomblob(16)));
    UPDATE copy SET uid = lower(hex(randomblob(16)));
    UPDATE deck_slot SET uid = lower(hex(randomblob(16)));
    CREATE UNIQUE INDEX location_uid ON location(uid);
    CREATE UNIQUE INDEX copy_uid ON copy(uid);
    CREATE UNIQUE INDEX deck_slot_uid ON deck_slot(uid);

    CREATE TABLE sync_state (
        id           INTEGER PRIMARY KEY CHECK (id = 1),
        device       TEXT NOT NULL,
        device_name  TEXT,
        tracking     INTEGER NOT NULL DEFAULT 0,
        applying     INTEGER NOT NULL DEFAULT 0,
        last_pushed  INTEGER NOT NULL DEFAULT 0,   -- change_log seq already sent
        last_pull    INTEGER NOT NULL DEFAULT 0,   -- server seq already received
        url          TEXT,
        token        TEXT,
        last_sync_at INTEGER
    );
    INSERT INTO sync_state (id, device) VALUES (1, lower(hex(randomblob(16))));

    -- AUTOINCREMENT: a number is never reused once the sent part of the log is deleted.
    CREATE TABLE change_log (
        seq INTEGER PRIMARY KEY AUTOINCREMENT,
        tbl TEXT NOT NULL,
        uid TEXT NOT NULL,
        at  INTEGER NOT NULL             -- milliseconds since 1970
    );

    CREATE TABLE sync_conflict (
        id      INTEGER PRIMARY KEY,
        at      INTEGER NOT NULL,
        summary TEXT NOT NULL,
        seen    INTEGER NOT NULL DEFAULT 0
    );

    CREATE TRIGGER location_uid AFTER INSERT ON location WHEN NEW.uid IS NULL BEGIN
        UPDATE location SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER location_log_ins AFTER INSERT ON location WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('location', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER location_log_upd AFTER UPDATE ON location WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('location', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER location_log_del AFTER DELETE ON location WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('location', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER copy_uid AFTER INSERT ON copy WHEN NEW.uid IS NULL BEGIN
        UPDATE copy SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER copy_log_ins AFTER INSERT ON copy WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('copy', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER copy_log_upd AFTER UPDATE ON copy WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('copy', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER copy_log_del AFTER DELETE ON copy WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('copy', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER deck_slot_uid AFTER INSERT ON deck_slot WHEN NEW.uid IS NULL BEGIN
        UPDATE deck_slot SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER deck_slot_log_ins AFTER INSERT ON deck_slot WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('deck_slot', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER deck_slot_log_upd AFTER UPDATE ON deck_slot WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('deck_slot', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER deck_slot_log_del AFTER DELETE ON deck_slot WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('deck_slot', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    -- A deck's notes and target bracket travel with its location record.
    CREATE TRIGGER deck_log_ins AFTER INSERT ON deck WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at)
        SELECT 'location', uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM location WHERE id = NEW.location_id AND uid IS NOT NULL;
    END;
    CREATE TRIGGER deck_log_upd AFTER UPDATE ON deck WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at)
        SELECT 'location', uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) FROM location WHERE id = NEW.location_id AND uid IS NOT NULL;
    END;
    -- A sorted-out shared card is identified by its card (oracle ID).
    CREATE TRIGGER reconciled_log_ins AFTER INSERT ON reconciled WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('reconciled', NEW.oracle_id, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER reconciled_log_upd AFTER UPDATE ON reconciled WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('reconciled', NEW.oracle_id, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER reconciled_log_del AFTER DELETE ON reconciled WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('reconciled', OLD.oracle_id, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    "#,
    // 6: the proxy list (phase 8): cards and tokens to print, synced like the rest.
    r#"
    CREATE TABLE proxy_entry (
        id          INTEGER PRIMARY KEY,
        uid         TEXT UNIQUE,
        -- card: the printing itself; token: an official token; zombie_copy: a Ratadrabik of
        -- Urborg copy of the card (2/2 black Zombie); copy_token: a plain copy token of the card.
        kind        TEXT NOT NULL CHECK (kind IN ('card', 'token', 'zombie_copy', 'copy_token')),
        scryfall_id TEXT NOT NULL REFERENCES printing(scryfall_id),
        qty         INTEGER NOT NULL CHECK (qty > 0),
        lang        TEXT NOT NULL DEFAULT 'en',
        deck_id     INTEGER REFERENCES location(id) ON DELETE SET NULL,
        selected    INTEGER NOT NULL DEFAULT 1,
        added_at    INTEGER NOT NULL
    );
    CREATE TRIGGER proxy_entry_uid AFTER INSERT ON proxy_entry WHEN NEW.uid IS NULL BEGIN
        UPDATE proxy_entry SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER proxy_entry_log_ins AFTER INSERT ON proxy_entry WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('proxy_entry', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER proxy_entry_log_upd AFTER UPDATE ON proxy_entry WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('proxy_entry', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER proxy_entry_log_del AFTER DELETE ON proxy_entry WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('proxy_entry', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    "#,
    // 7: the wishlist (phase 9): cards to buy, any printing unless one is pinned. Synced.
    r#"
    CREATE TABLE wish_entry (
        id          INTEGER PRIMARY KEY,
        uid         TEXT UNIQUE,
        oracle_id   TEXT NOT NULL REFERENCES card(oracle_id),
        scryfall_id TEXT REFERENCES printing(scryfall_id),
        qty         INTEGER NOT NULL CHECK (qty > 0),
        deck_id     INTEGER REFERENCES location(id) ON DELETE SET NULL,
        added_at    INTEGER NOT NULL
    );
    CREATE TRIGGER wish_entry_uid AFTER INSERT ON wish_entry WHEN NEW.uid IS NULL BEGIN
        UPDATE wish_entry SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER wish_entry_log_ins AFTER INSERT ON wish_entry WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('wish_entry', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER wish_entry_log_upd AFTER UPDATE ON wish_entry WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('wish_entry', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER wish_entry_log_del AFTER DELETE ON wish_entry WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('wish_entry', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    "#,
    // 8: answers from EDHREC and Commander Spellbook, kept for a while (never synced).
    r#"
    CREATE TABLE web_cache (
        key        TEXT PRIMARY KEY,
        fetched_at INTEGER NOT NULL,
        body       TEXT NOT NULL
    );
    "#,
    // 9: theme colours computed from an art crop (phase 13, see palette.rs). Never synced.
    r#"
    CREATE TABLE art_palette (
        scryfall_id TEXT PRIMARY KEY,
        tint        INTEGER NOT NULL,
        accent      INTEGER NOT NULL,
        light       INTEGER NOT NULL
    );
    "#,
    // 10: phase 13 data. Synced: a deck's accent chosen by hand, "Buy first" on the wishlist,
    // player profiles (Warren's own and recurring opponents) and the game log. On this device
    // only: every card that can be a commander (for naming opponents' commanders offline) and
    // the game in progress (saved after every change, offered back on startup).
    r#"
    ALTER TABLE deck ADD COLUMN accent INTEGER;               -- hue 0-359; NULL = from the commander art
    ALTER TABLE wish_entry ADD COLUMN buy_first INTEGER NOT NULL DEFAULT 0;

    CREATE TABLE profile (
        id         INTEGER PRIMARY KEY,
        uid        TEXT UNIQUE,
        name       TEXT NOT NULL,
        is_me      INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
    );
    CREATE TRIGGER profile_uid AFTER INSERT ON profile WHEN NEW.uid IS NULL BEGIN
        UPDATE profile SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER profile_log_ins AFTER INSERT ON profile WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('profile', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER profile_log_upd AFTER UPDATE ON profile WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('profile', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER profile_log_del AFTER DELETE ON profile WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('profile', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;

    CREATE TABLE game (
        id        INTEGER PRIMARY KEY,
        uid       TEXT UNIQUE,
        deck_id   INTEGER REFERENCES location(id) ON DELETE SET NULL,
        deck_name TEXT NOT NULL DEFAULT '',                 -- kept if the deck is deleted later
        result    TEXT NOT NULL CHECK (result IN ('win', 'loss', 'draw')),
        players   INTEGER NOT NULL CHECK (players BETWEEN 2 AND 6),
        -- JSON list, one per opponent: {"profile": uid or null, "name", "commanders": [oracle ids], "winner": bool}
        opponents TEXT NOT NULL DEFAULT '[]',
        played_at INTEGER NOT NULL,                         -- Unix time
        turns     INTEGER,
        note      TEXT NOT NULL DEFAULT ''
    );
    CREATE INDEX game_played ON game(played_at);
    CREATE TRIGGER game_uid AFTER INSERT ON game WHEN NEW.uid IS NULL BEGIN
        UPDATE game SET uid = lower(hex(randomblob(16))) WHERE id = NEW.id;
    END;
    CREATE TRIGGER game_log_ins AFTER INSERT ON game WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('game', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER game_log_upd AFTER UPDATE ON game WHEN NEW.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('game', NEW.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER game_log_del AFTER DELETE ON game WHEN OLD.uid IS NOT NULL AND (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('game', OLD.uid, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;

    CREATE TABLE commander_option (
        oracle_id      TEXT PRIMARY KEY,
        name           TEXT NOT NULL,
        color_identity TEXT NOT NULL,
        scryfall_id    TEXT NOT NULL,                       -- the printing whose art is shown
        art_url        TEXT
    );
    CREATE INDEX commander_option_name ON commander_option(name);
    CREATE INDEX commander_option_printing ON commander_option(scryfall_id);

    CREATE TABLE live_game (
        id         INTEGER PRIMARY KEY CHECK (id = 1),
        state      TEXT NOT NULL,                           -- JSON, owned by the interface
        updated_at INTEGER NOT NULL
    );
    "#,
    // 11: the wishlist's prices, one a day per wished card (or pinned printing), to notice price drops.
    // Each device records its own; never synced.
    r#"
    CREATE TABLE price_history (
        oracle_id TEXT NOT NULL,
        pinned    TEXT NOT NULL DEFAULT '',                 -- the pinned printing, '' = cheapest printing
        day       INTEGER NOT NULL,                         -- days since 1970-01-01 (UTC)
        eur       REAL NOT NULL,
        PRIMARY KEY (oracle_id, pinned, day)
    );
    "#,
    // 12: the wishlist's price history syncs after all (Warren's choice): logged like `reconciled`,
    // its uid made of the key ("oracle_id|pinned|day").
    r#"
    CREATE TRIGGER price_history_log_ins AFTER INSERT ON price_history WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('price_history', NEW.oracle_id || '|' || NEW.pinned || '|' || NEW.day, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER price_history_log_upd AFTER UPDATE ON price_history WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('price_history', NEW.oracle_id || '|' || NEW.pinned || '|' || NEW.day, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    CREATE TRIGGER price_history_log_del AFTER DELETE ON price_history WHEN (SELECT tracking AND NOT applying FROM sync_state) BEGIN
        INSERT INTO change_log (tbl, uid, at) VALUES ('price_history', OLD.oracle_id || '|' || OLD.pinned || '|' || OLD.day, CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER));
    END;
    "#,
    // 13: an opponent's usual commanders, saved by hand (JSON: a list of lists of oracle ids, two for
    // partners). Synced with the profile.
    r#"
    ALTER TABLE profile ADD COLUMN commanders TEXT NOT NULL DEFAULT '[]';
    "#,
    // 14: an opponent's commanders hidden by hand (played in logged games but not wanted on the list).
    r#"
    ALTER TABLE profile ADD COLUMN hidden_commanders TEXT NOT NULL DEFAULT '[]';
    "#,
    // 15: the kind of deck aimed for, an EDHREC theme of its commander (slug, e.g. "reanimator"),
    // next to the bracket aimed for. Synced with the deck.
    r#"
    ALTER TABLE deck ADD COLUMN theme TEXT;
    "#,
    // 16: French card names, type lines and rules text from Scryfall's French printings (see
    // french.rs). Display only, never synced: each device asks Scryfall. `fold` = the name in lower
    // case without accents, for search. A card Scryfall has no French for keeps a row with no name.
    r#"
    CREATE TABLE card_fr (
        oracle_id   TEXT PRIMARY KEY,
        name        TEXT,
        fold        TEXT,
        type_line   TEXT,
        oracle_text TEXT,
        faces       TEXT NOT NULL DEFAULT '[]',
        checked_at  INTEGER NOT NULL
    );
    "#,
    // 17: French flavour text too. Asked again from Scryfall for every card (rows emptied).
    r#"
    ALTER TABLE card_fr ADD COLUMN flavor_text TEXT;
    DELETE FROM card_fr;
    "#,
];

pub fn open(path: &Path) -> Result<Connection> {
    let mut conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    crate::undo::install(&conn)?;
    Ok(conn)
}

pub fn open_in_memory() -> Result<Connection> {
    let mut conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    migrate(&mut conn)?;
    crate::undo::install(&conn)?;
    Ok(conn)
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let current: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Stores (or updates) the cards Scryfall returned. Returns how many were stored.
pub fn store_cards(conn: &mut Connection, cards: &[(ScryCard, serde_json::Value)]) -> Result<usize> {
    let tx = conn.transaction()?;
    let t = now();
    let mut n = 0;
    for (card, raw) in cards {
        let Some((c, p)) = card.to_rows() else { continue };
        upsert_card(&tx, &c, t)?;
        upsert_printing(&tx, &p, raw, t)?;
        n += 1;
    }
    tx.commit()?;
    Ok(n)
}

fn upsert_card(conn: &Connection, c: &CardRow, t: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO card (oracle_id, name, layout, mana_cost, cmc, type_line, oracle_text, colors,
            color_identity, produced_mana, keywords, game_changer, commander_legality, faces, tokens,
            power, toughness, loyalty, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
         ON CONFLICT(oracle_id) DO UPDATE SET
            name=excluded.name, layout=excluded.layout, mana_cost=excluded.mana_cost, cmc=excluded.cmc,
            type_line=excluded.type_line, oracle_text=excluded.oracle_text, colors=excluded.colors,
            color_identity=excluded.color_identity, produced_mana=excluded.produced_mana,
            keywords=excluded.keywords, game_changer=excluded.game_changer,
            commander_legality=excluded.commander_legality, faces=excluded.faces, tokens=excluded.tokens,
            power=excluded.power, toughness=excluded.toughness, loyalty=excluded.loyalty,
            updated_at=excluded.updated_at",
        params![
            c.oracle_id,
            c.name,
            c.layout,
            c.mana_cost,
            c.cmc,
            c.type_line,
            c.oracle_text,
            c.colors,
            c.color_identity,
            c.produced_mana,
            serde_json::to_string(&c.keywords)?,
            c.game_changer,
            c.commander_legality,
            serde_json::to_string(&c.faces)?,
            serde_json::to_string(&c.tokens)?,
            c.power,
            c.toughness,
            c.loyalty,
            t
        ],
    )?;
    Ok(())
}

fn upsert_printing(conn: &Connection, p: &PrintingRow, raw: &serde_json::Value, t: i64) -> Result<()> {
    let back = p.back.clone().unwrap_or_default();
    conn.execute(
        "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang,
            artist, printed_name, img_small, img_normal, img_large, img_png, img_art_crop,
            back_small, back_normal, back_large, back_png, back_art_crop,
            price_eur, price_eur_foil, raw, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23)
         ON CONFLICT(scryfall_id) DO UPDATE SET
            oracle_id=excluded.oracle_id, set_code=excluded.set_code, set_name=excluded.set_name,
            collector_number=excluded.collector_number, rarity=excluded.rarity, lang=excluded.lang,
            artist=excluded.artist, printed_name=excluded.printed_name,
            img_small=excluded.img_small, img_normal=excluded.img_normal, img_large=excluded.img_large,
            img_png=excluded.img_png, img_art_crop=excluded.img_art_crop,
            back_small=excluded.back_small, back_normal=excluded.back_normal, back_large=excluded.back_large,
            back_png=excluded.back_png, back_art_crop=excluded.back_art_crop,
            price_eur=excluded.price_eur, price_eur_foil=excluded.price_eur_foil,
            raw=excluded.raw, updated_at=excluded.updated_at",
        params![
            p.scryfall_id,
            p.oracle_id,
            p.set_code,
            p.set_name,
            p.collector_number,
            p.rarity,
            p.lang,
            p.artist,
            p.printed_name,
            p.front.small,
            p.front.normal,
            p.front.large,
            p.front.png,
            p.front.art_crop,
            back.small,
            back.normal,
            back.large,
            back.png,
            back.art_crop,
            p.price_eur,
            p.price_eur_foil,
            raw.to_string(),
            t
        ],
    )?;
    Ok(())
}

/// Image sizes Scryfall offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSize {
    Small,
    Normal,
    Large,
    Png,
    ArtCrop,
}

impl ImageSize {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "small" => Self::Small,
            "normal" => Self::Normal,
            "large" => Self::Large,
            "png" => Self::Png,
            "art_crop" => Self::ArtCrop,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Normal => "normal",
            Self::Large => "large",
            Self::Png => "png",
            Self::ArtCrop => "art_crop",
        }
    }
    pub fn extension(self) -> &'static str {
        if self == Self::Png { "png" } else { "jpg" }
    }
    fn pick(self, f: &FaceImages) -> Option<String> {
        match self {
            Self::Small => f.small.clone(),
            Self::Normal => f.normal.clone(),
            Self::Large => f.large.clone(),
            Self::Png => f.png.clone(),
            Self::ArtCrop => f.art_crop.clone(),
        }
    }
}

/// The Scryfall link of one image of a printing, if the printing is known.
pub fn image_url(conn: &Connection, scryfall_id: &str, size: ImageSize, back: bool) -> Result<Option<String>> {
    let prefix = if back { "back" } else { "img" };
    let sql = format!(
        "SELECT {p}_small, {p}_normal, {p}_large, {p}_png, {p}_art_crop FROM printing WHERE scryfall_id = ?1",
        p = prefix
    );
    let imgs = conn
        .query_row(&sql, [scryfall_id], |r| {
            Ok(FaceImages {
                small: r.get(0)?,
                normal: r.get(1)?,
                large: r.get(2)?,
                png: r.get(3)?,
                art_crop: r.get(4)?,
            })
        })
        .optional()?;
    if let Some(url) = imgs.and_then(|f| size.pick(&f)) {
        return Ok(Some(url));
    }
    // Commanders known only from the offline list (an opponent's commander): its art crop.
    if back || size != ImageSize::ArtCrop {
        return Ok(None);
    }
    Ok(conn
        .query_row("SELECT art_url FROM commander_option WHERE scryfall_id = ?1", [scryfall_id], |r| r.get(0))
        .optional()?
        .flatten())
}

/// Scryfall IDs of printings whose data is older than `max_age_secs`.
pub fn stale_printings(conn: &Connection, max_age_secs: i64) -> Result<Vec<String>> {
    let mut st = conn.prepare("SELECT scryfall_id FROM printing WHERE updated_at < ?1")?;
    let ids = st
        .query_map([now() - max_age_secs], |r| r.get(0))?
        .collect::<std::result::Result<Vec<String>, _>>()?;
    Ok(ids)
}

/// A short description of a printing, for the interface.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PrintingSummary {
    pub scryfall_id: String,
    pub name: String,
    pub set_code: String,
    pub collector_number: String,
    pub rarity: String,
    pub mana_cost: Option<String>,
    pub type_line: String,
    pub colors: String,
    pub has_back: bool,
    pub price_eur: Option<f64>,
}

pub fn printing_summaries(conn: &Connection, ids: &[String]) -> Result<Vec<PrintingSummary>> {
    let mut st = conn.prepare(
        "SELECT p.scryfall_id, c.name, p.set_code, p.collector_number, p.rarity, c.mana_cost, c.type_line,
                c.colors, p.back_small IS NOT NULL, p.price_eur
         FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
    )?;
    let mut out = Vec::new();
    for id in ids {
        let row = st
            .query_row([id], |r| {
                Ok(PrintingSummary {
                    scryfall_id: r.get(0)?,
                    name: r.get(1)?,
                    set_code: r.get(2)?,
                    collector_number: r.get(3)?,
                    rarity: r.get(4)?,
                    mana_cost: r.get(5)?,
                    type_line: r.get(6)?,
                    colors: r.get(7)?,
                    has_back: r.get(8)?,
                    price_eur: r.get(9)?,
                })
            })
            .optional()?;
        out.extend(row);
    }
    Ok(out)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DbCounts {
    pub cards: i64,
    pub printings: i64,
}

pub fn counts(conn: &Connection) -> Result<DbCounts> {
    Ok(DbCounts {
        cards: conn.query_row("SELECT COUNT(*) FROM card", [], |r| r.get(0))?,
        printings: conn.query_row("SELECT COUNT(*) FROM printing", [], |r| r.get(0))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> (ScryCard, serde_json::Value) {
        let text = match name {
            "normal" => include_str!("../tests/fixtures/normal.json"),
            "transform" => include_str!("../tests/fixtures/transform.json"),
            _ => unreachable!(),
        };
        (serde_json::from_str(text).unwrap(), serde_json::from_str(text).unwrap())
    }

    #[test]
    fn store_and_read_back() {
        let mut db = open_in_memory().unwrap();
        let cards = vec![fixture("normal"), fixture("transform")];
        assert_eq!(store_cards(&mut db, &cards).unwrap(), 2);
        // Storing again updates instead of duplicating.
        store_cards(&mut db, &cards).unwrap();
        let c = counts(&db).unwrap();
        assert_eq!((c.cards, c.printings), (2, 2));

        let id = "aaaaaaaa-0000-0000-0000-000000000002".to_string();
        let s = printing_summaries(&db, &[id.clone()]).unwrap();
        assert_eq!(s[0].name, "Voltaic Visionary // Volt-Charged Berserker");
        assert!(s[0].has_back);

        let back = image_url(&db, &id, ImageSize::Small, true).unwrap().unwrap();
        assert!(back.contains("/back/"));
        assert_eq!(image_url(&db, "missing", ImageSize::Small, false).unwrap(), None);
        assert!(stale_printings(&db, 3600).unwrap().is_empty());
    }
}
