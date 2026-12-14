//! Card lists downloaded from Scryfall searches and kept offline, refreshed weekly at most:
//! which cards can be a commander, which are Game Changers, and which count as mass land denial or
//! extra turns for the bracket estimate (Scryfall's community tags).

use crate::db::now;
use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

/// (tag stored in `card_tag`, Scryfall search that fills it)
pub const SEARCHES: &[(&str, &str)] = &[
    (COMMANDER, "is:commander"),
    (MASS_LAND_DENIAL, "otag:mass-land-denial"),
    (EXTRA_TURN, "otag:extra-turn"),
    (RAMP, "otag:ramp f:commander"),
    (DRAW, "otag:draw f:commander"),
    (REMOVAL, "otag:removal f:commander"),
    (BOARD_WIPE, "otag:board-wipe f:commander"),
    (GAME_CHANGER, "is:gamechanger"),
];
/// Roles used by the deck-building help (Scryfall's community tags).
pub const RAMP: &str = "ramp";
pub const DRAW: &str = "draw";
pub const REMOVAL: &str = "removal";
pub const BOARD_WIPE: &str = "board-wipe";
pub const ROLES: [&str; 4] = [RAMP, DRAW, REMOVAL, BOARD_WIPE];
pub const COMMANDER: &str = "commander";
pub const MASS_LAND_DENIAL: &str = "mass-land-denial";
pub const EXTRA_TURN: &str = "extra-turn";
/// The official Game Changers list. Each card's own flag only changes when its data is refreshed;
/// this list follows a change of the list within a week.
pub const GAME_CHANGER: &str = "game-changer";

pub const WEEK: i64 = 7 * 86_400;

fn meta_key(tag: &str) -> String {
    format!("tag:{tag}")
}

/// Tags whose list is missing or older than `max_age` seconds.
pub fn stale(conn: &Connection, max_age: i64) -> Result<Vec<&'static str>> {
    let mut out = Vec::new();
    for (tag, _) in SEARCHES {
        let at: Option<i64> = conn
            .query_row("SELECT updated_at FROM cache_meta WHERE key = ?1", [meta_key(tag)], |r| r.get(0))
            .optional()?;
        // The commander search also fills the offline commander list (migration 10): an empty list
        // means it has to run again, whatever its date.
        let list_missing = *tag == COMMANDER
            && !conn.query_row("SELECT EXISTS (SELECT 1 FROM commander_option)", [], |r| r.get::<_, bool>(0))?;
        if list_missing || at.map_or(true, |t| now() - t > max_age) {
            out.push(*tag);
        }
    }
    Ok(out)
}

/// Replaces a tag's list.
pub fn store(conn: &mut Connection, tag: &str, oracle_ids: &[String]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM card_tag WHERE tag = ?1", [tag])?;
    {
        let mut ins = tx.prepare("INSERT OR IGNORE INTO card_tag (tag, oracle_id) VALUES (?1, ?2)")?;
        for id in oracle_ids {
            ins.execute(params![tag, id])?;
        }
    }
    tx.execute(
        "INSERT INTO cache_meta (key, updated_at) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET updated_at = excluded.updated_at",
        params![meta_key(tag), now()],
    )?;
    tx.commit()?;
    Ok(())
}

/// Every downloaded list, and which lists have been downloaded at all.
#[derive(Debug, Default)]
pub struct Tags {
    lists: HashMap<String, HashSet<String>>,
}

impl Tags {
    pub fn load(conn: &Connection) -> Result<Self> {
        let mut lists: HashMap<String, HashSet<String>> = HashMap::new();
        let mut st = conn.prepare("SELECT key FROM cache_meta WHERE key LIKE 'tag:%'")?;
        for key in st.query_map([], |r| r.get::<_, String>(0))? {
            lists.entry(key?.trim_start_matches("tag:").to_string()).or_default();
        }
        let mut st = conn.prepare("SELECT tag, oracle_id FROM card_tag")?;
        for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (tag, id) = row?;
            lists.entry(tag).or_default().insert(id);
        }
        Ok(Self { lists })
    }

    /// None when the list has never been downloaded (no network yet).
    pub fn has(&self, tag: &str, oracle_id: &str) -> Option<bool> {
        self.lists.get(tag).map(|l| l.contains(oracle_id))
    }

    pub fn known(&self, tag: &str) -> bool {
        self.lists.contains_key(tag)
    }

    /// Can this card lead a deck? Scryfall's list says so, or the card itself does: a legendary
    /// creature (front face), a Background, or "can be your commander". The card's own text counts
    /// because the offline list can be a week older than a newly released card.
    pub fn can_lead(&self, oracle_id: &str, type_line: &str, oracle_text: &str) -> bool {
        let front = type_line.split(" // ").next().unwrap_or("");
        self.has(COMMANDER, oracle_id) == Some(true)
            || (front.contains("Legendary") && front.contains("Creature"))
            || front.contains("Background")
            || oracle_text.contains("can be your commander")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[test]
    fn store_and_staleness() {
        let mut conn = db::open_in_memory().unwrap();
        assert_eq!(stale(&conn, WEEK).unwrap().len(), SEARCHES.len());
        let t = Tags::load(&conn).unwrap();
        assert_eq!(t.has(COMMANDER, "x"), None, "never downloaded");

        store(&mut conn, COMMANDER, &["a".into(), "b".into()]).unwrap();
        store(&mut conn, EXTRA_TURN, &[]).unwrap();
        store(&mut conn, GAME_CHANGER, &[]).unwrap();
        for role in ROLES {
            store(&mut conn, role, &[]).unwrap();
        }
        assert_eq!(stale(&conn, WEEK).unwrap(), vec![COMMANDER, MASS_LAND_DENIAL], "commander list still empty");
        let opt = crate::games::CommanderOption {
            oracle_id: "a".into(),
            name: "A".into(),
            color_identity: String::new(),
            scryfall_id: "s".into(),
            art_url: None,
        };
        crate::games::store_commander_options(&mut conn, &[opt]).unwrap();
        assert_eq!(stale(&conn, WEEK).unwrap(), vec![MASS_LAND_DENIAL]);
        let t = Tags::load(&conn).unwrap();
        assert_eq!(t.has(COMMANDER, "a"), Some(true));
        assert_eq!(t.has(COMMANDER, "z"), Some(false));
        assert_eq!(t.has(EXTRA_TURN, "a"), Some(false), "downloaded but empty");
        store(&mut conn, COMMANDER, &["c".into()]).unwrap();
        assert_eq!(Tags::load(&conn).unwrap().has(COMMANDER, "a"), Some(false), "replaced");

        // A card newer than the list still leads when its type line says so.
        let t = Tags::load(&conn).unwrap();
        assert!(t.can_lead("new", "Legendary Creature — Vulcan Human Scientist", ""));
        assert!(t.can_lead("c", "Instant", ""), "on the list");
        assert!(t.can_lead("x", "Legendary Planeswalker — Teferi", "Teferi can be your commander."));
        assert!(t.can_lead("x", "Legendary Enchantment — Background", ""));
        assert!(!t.can_lead("x", "Legendary Artifact", ""));
        assert!(!t.can_lead("x", "Creature — Zombie // Legendary Creature — Zombie", ""), "back face only");
    }
}
