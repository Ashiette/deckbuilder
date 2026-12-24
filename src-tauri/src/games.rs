//! Phase 13 data: player profiles (Warren's own and recurring opponents), the game log, the game in
//! progress, and the offline list of every card that can be a commander (to name opponents'
//! commanders without a network).

use crate::i18n::{tr};
use crate::db::now;
use crate::error::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

// ---------- Profiles ----------

#[derive(Debug, Serialize)]
pub struct Profile {
    pub id: i64,
    pub uid: String,
    pub name: String,
    pub is_me: bool,
    /// Games logged with this opponent at the table, and how they went for Warren.
    pub games: i64,
    pub wins: i64,
    pub losses: i64,
    /// Games this opponent won against Warren (a team win shared with them is not one).
    pub their_wins: i64,
    /// Their commanders: saved by hand first, then those they played in logged games (most played first).
    pub commanders: Vec<ProfileCommanders>,
    /// Commanders from logged games hidden by hand (oracle ids, sorted).
    pub hidden_commanders: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileCommanders {
    /// One commander, or two with partners.
    pub commanders: Vec<CommanderRef>,
    /// Saved by hand on the profile (can be removed there).
    pub saved: bool,
    /// Logged games where they played it.
    pub games: i64,
}

/// An opponent's saved commanders (oracle ids, one list per deck).
fn saved_commanders(json: &str) -> Vec<Vec<String>> {
    serde_json::from_str(json).unwrap_or_default()
}

fn clean_sets(sets: &[Vec<String>]) -> Vec<Vec<String>> {
    sets.iter()
        .filter(|c| !c.is_empty())
        .map(|c| {
            let mut c: Vec<String> = c.iter().take(2).cloned().collect();
            c.sort();
            c
        })
        .collect()
}

/// Saves an opponent's usual commanders, and those hidden from their list (played in logged games, not wanted).
pub fn set_profile_commanders(conn: &Connection, id: i64, commanders: &[Vec<String>], hidden: &[Vec<String>]) -> Result<()> {
    conn.execute(
        "UPDATE profile SET commanders = ?1, hidden_commanders = ?2 WHERE id = ?3",
        params![serde_json::to_string(&clean_sets(commanders))?, serde_json::to_string(&clean_sets(hidden))?, id],
    )?;
    Ok(())
}

pub fn profiles(conn: &Connection) -> Result<Vec<Profile>> {
    let mut st = conn.prepare("SELECT id, uid, name, is_me, commanders, hidden_commanders FROM profile ORDER BY is_me DESC, name COLLATE NOCASE")?;
    let rows = st
        .query_map([], |r| {
            Ok((
                Profile { id: r.get(0)?, uid: r.get(1)?, name: r.get(2)?, is_me: r.get(3)?, games: 0, wins: 0, losses: 0, their_wins: 0, commanders: Vec::new(), hidden_commanders: Vec::new() },
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // Per profile: commander sets (sorted oracle ids) → (saved, games).
    let mut sets: Vec<Vec<(Vec<String>, bool, i64)>> = Vec::new();
    let mut list = Vec::new();
    let mut hidden: Vec<Vec<Vec<String>>> = Vec::new();
    for (p, json, hid) in rows {
        let mut h = saved_commanders(&hid);
        h.iter_mut().for_each(|c| c.sort());
        hidden.push(h);
        let mut saved = saved_commanders(&json);
        saved.iter_mut().for_each(|c| c.sort());
        sets.push(saved.into_iter().map(|c| (c, true, 0)).collect());
        list.push(p);
    }
    for g in stored_games(conn)? {
        for o in &g.opponents {
            let Some(k) = list.iter().position(|p| Some(&p.uid) == o.profile.as_ref()) else { continue };
            if !o.commanders.is_empty() {
                let mut key = o.commanders.clone();
                key.sort();
                match sets[k].iter_mut().find(|(c, _, _)| *c == key) {
                    Some(e) => e.2 += 1,
                    None => sets[k].push((key, false, 1)),
                }
            }
            let p = &mut list[k];
            p.games += 1;
            match g.result.as_str() {
                "win" => p.wins += 1,
                "loss" => p.losses += 1,
                _ => {}
            }
            if o.winner && g.result == "loss" {
                p.their_wins += 1;
            }
        }
    }
    for ((p, mut s), h) in list.iter_mut().zip(sets).zip(hidden) {
        s.retain(|(c, saved, _)| *saved || !h.contains(c));
        p.hidden_commanders = h;
        s.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
        for (ids, saved, games) in s {
            let commanders = ids.iter().map(|o| commander_ref(conn, o)).collect::<Result<Vec<_>>>()?;
            p.commanders.push(ProfileCommanders { commanders, saved, games });
        }
    }
    Ok(list)
}

/// Creates (no id) or renames a profile. Only one profile is Warren's own.
pub fn save_profile(conn: &Connection, id: Option<i64>, name: &str, is_me: bool) -> Result<i64> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Other(tr("a profile needs a name", "un profil a besoin d'un nom").into()));
    }
    if is_me {
        conn.execute("UPDATE profile SET is_me = 0 WHERE is_me AND id IS NOT ?1", [id])?;
    }
    match id {
        Some(id) => {
            conn.execute("UPDATE profile SET name = ?1, is_me = ?2 WHERE id = ?3", params![name, is_me, id])?;
            Ok(id)
        }
        None => {
            conn.execute("INSERT INTO profile (name, is_me, created_at) VALUES (?1, ?2, ?3)", params![name, is_me, now()])?;
            Ok(conn.last_insert_rowid())
        }
    }
}

/// Removes a profile. Logged games keep the name it had.
pub fn delete_profile(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM profile WHERE id = ?1", [id])?;
    Ok(())
}

// ---------- Games ----------

/// One opponent of a logged game, as stored (JSON in `game.opponents`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Opponent {
    /// The profile's uid, or None for an unnamed "Player N".
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub name: String,
    /// Oracle ids: one commander, or two with partners.
    #[serde(default)]
    pub commanders: Vec<String>,
    /// This player won the game (the crown). Several can: a winning team, and in a game Warren won, his teammates.
    #[serde(default)]
    pub winner: bool,
}

#[derive(Debug, Deserialize)]
pub struct GameInput {
    /// None for a new game.
    pub id: Option<i64>,
    pub deck_id: Option<i64>,
    pub result: String,
    pub players: i64,
    pub opponents: Vec<Opponent>,
    pub played_at: i64,
    pub turns: Option<i64>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CommanderRef {
    pub oracle_id: String,
    pub name: String,
    /// A printing whose art can be shown (`cardImage(id, "art_crop")`), when one is known.
    pub scryfall_id: Option<String>,
    pub color_identity: String,
}

#[derive(Debug, Serialize)]
pub struct OpponentView {
    pub profile: Option<String>,
    /// The profile's current name, else the name stored with the game.
    pub name: String,
    pub commanders: Vec<CommanderRef>,
    pub winner: bool,
}

#[derive(Debug, Serialize)]
pub struct Game {
    pub id: i64,
    pub deck_id: Option<i64>,
    pub deck_name: String,
    /// Warren's commanders for this game (the deck's, as it is now).
    pub commanders: Vec<CommanderRef>,
    pub result: String,
    pub players: i64,
    pub opponents: Vec<OpponentView>,
    pub played_at: i64,
    pub turns: Option<i64>,
    pub note: String,
}

struct StoredGame {
    id: i64,
    deck_id: Option<i64>,
    deck_name: String,
    result: String,
    players: i64,
    opponents: Vec<Opponent>,
    played_at: i64,
    turns: Option<i64>,
    note: String,
}

fn stored_games(conn: &Connection) -> Result<Vec<StoredGame>> {
    let mut st = conn.prepare(
        "SELECT g.id, g.deck_id, COALESCE(l.name, g.deck_name), g.result, g.players, g.opponents, g.played_at, g.turns, g.note
         FROM game g LEFT JOIN location l ON l.id = g.deck_id ORDER BY g.played_at DESC, g.id DESC",
    )?;
    let v = st
        .query_map([], |r| {
            let opponents: String = r.get(5)?;
            Ok(StoredGame {
                id: r.get(0)?,
                deck_id: r.get(1)?,
                deck_name: r.get(2)?,
                result: r.get(3)?,
                players: r.get(4)?,
                opponents: serde_json::from_str(&opponents).unwrap_or_default(),
                played_at: r.get(6)?,
                turns: r.get(7)?,
                note: r.get(8)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

/// A commander by oracle id: from the collection's cards, else the offline commander list.
pub fn commander_ref(conn: &Connection, oracle_id: &str) -> Result<CommanderRef> {
    let known = conn
        .query_row(
            "SELECT c.name, c.color_identity,
                    (SELECT scryfall_id FROM printing WHERE oracle_id = c.oracle_id AND img_art_crop IS NOT NULL
                     ORDER BY lang = 'en' DESC LIMIT 1)
             FROM card c WHERE c.oracle_id = ?1",
            [oracle_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)),
        )
        .optional()?;
    let option = conn
        .query_row("SELECT name, color_identity, scryfall_id FROM commander_option WHERE oracle_id = ?1", [oracle_id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .optional()?;
    Ok(match (known, option) {
        (Some((name, ci, Some(id))), _) => CommanderRef { oracle_id: oracle_id.into(), name, scryfall_id: Some(id), color_identity: ci },
        (_, Some((name, ci, id))) => CommanderRef { oracle_id: oracle_id.into(), name, scryfall_id: Some(id), color_identity: ci },
        (Some((name, ci, None)), None) => CommanderRef { oracle_id: oracle_id.into(), name, scryfall_id: None, color_identity: ci },
        (None, None) => CommanderRef { oracle_id: oracle_id.into(), name: tr("Unknown commander", "Commandant inconnu").into(), scryfall_id: None, color_identity: String::new() },
    })
}

/// The commanders of one of Warren's decks (commander board).
fn deck_commanders(conn: &Connection, deck_id: i64) -> Result<Vec<CommanderRef>> {
    let ids: Vec<String> = conn
        .prepare("SELECT oracle_id FROM deck_slot WHERE deck_id = ?1 AND board = 'commander' ORDER BY id")?
        .query_map([deck_id], |r| r.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ids.iter().map(|id| commander_ref(conn, id)).collect()
}

/// Every logged game, newest first.
pub fn games(conn: &Connection) -> Result<Vec<Game>> {
    let names: Vec<(String, String)> = conn
        .prepare("SELECT uid, name FROM profile")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let mut out = Vec::new();
    for g in stored_games(conn)? {
        let opponents = g
            .opponents
            .into_iter()
            .map(|o| {
                let name = o
                    .profile
                    .as_ref()
                    .and_then(|uid| names.iter().find(|(u, _)| u == uid))
                    .map(|(_, n)| n.clone())
                    .unwrap_or(o.name);
                Ok(OpponentView {
                    commanders: o.commanders.iter().map(|id| commander_ref(conn, id)).collect::<Result<_>>()?,
                    profile: o.profile,
                    name,
                    winner: o.winner,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        out.push(Game {
            id: g.id,
            deck_id: g.deck_id,
            commanders: match g.deck_id {
                Some(d) => deck_commanders(conn, d)?,
                None => Vec::new(),
            },
            deck_name: g.deck_name,
            result: g.result,
            players: g.players,
            opponents,
            played_at: g.played_at,
            turns: g.turns,
            note: g.note,
        });
    }
    Ok(out)
}

/// Logs a new game (no id) or saves changes to one.
pub fn save_game(conn: &Connection, g: &GameInput) -> Result<i64> {
    if !["win", "loss", "draw"].contains(&g.result.as_str()) {
        return Err(Error::Other(format!("unknown result {}", g.result)));
    }
    if !(2..=6).contains(&g.players) {
        return Err(Error::Other(tr("a game has 2 to 6 players", "une partie a de 2 à 6 joueurs").into()));
    }
    if g.opponents.len() as i64 > g.players - 1 {
        return Err(Error::Other(tr("more opponents than seats", "plus d'adversaires que de places").into()));
    }
    let deck_name: String = match g.deck_id {
        Some(d) => conn.query_row("SELECT name FROM location WHERE id = ?1", [d], |r| r.get(0)).optional()?.unwrap_or_default(),
        None => String::new(),
    };
    let opponents = serde_json::to_string(&g.opponents)?;
    let note = g.note.trim();
    match g.id {
        Some(id) => {
            conn.execute(
                "UPDATE game SET deck_id = ?1, deck_name = ?2, result = ?3, players = ?4, opponents = ?5,
                    played_at = ?6, turns = ?7, note = ?8 WHERE id = ?9",
                params![g.deck_id, deck_name, g.result, g.players, opponents, g.played_at, g.turns, note, id],
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO game (deck_id, deck_name, result, players, opponents, played_at, turns, note)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![g.deck_id, deck_name, g.result, g.players, opponents, g.played_at, g.turns, note],
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

pub fn delete_game(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM game WHERE id = ?1", [id])?;
    Ok(())
}

/// What a new game starts from: the deck and table size of the last logged game.
#[derive(Debug, Serialize, Default, PartialEq)]
pub struct GameDefaults {
    pub deck_id: Option<i64>,
    pub players: i64,
}

pub fn game_defaults(conn: &Connection) -> Result<GameDefaults> {
    Ok(conn
        .query_row(
            "SELECT g.deck_id, g.players FROM game g LEFT JOIN location l ON l.id = g.deck_id
             ORDER BY g.played_at DESC, g.id DESC LIMIT 1",
            [],
            |r| Ok(GameDefaults { deck_id: r.get(0)?, players: r.get(1)? }),
        )
        .optional()?
        .unwrap_or(GameDefaults { deck_id: None, players: 4 }))
}

/// Decks by number of logged games, most played first (ties: most recently played).
pub fn most_played(conn: &Connection) -> Result<Vec<(i64, i64)>> {
    let v = conn
        .prepare(
            "SELECT deck_id, COUNT(*) FROM game WHERE deck_id IS NOT NULL
             GROUP BY deck_id ORDER BY COUNT(*) DESC, MAX(played_at) DESC",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

// ---------- The game in progress ----------

/// The saved table (JSON written by the interface), if a game is going.
pub fn live_game(conn: &Connection) -> Result<Option<(String, i64)>> {
    Ok(conn.query_row("SELECT state, updated_at FROM live_game WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

/// Saved after every change, so the game survives the app being closed or killed.
pub fn save_live_game(conn: &Connection, state: &str) -> Result<()> {
    serde_json::from_str::<serde_json::Value>(state)?;
    conn.execute(
        "INSERT INTO live_game (id, state, updated_at) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET state = excluded.state, updated_at = excluded.updated_at",
        params![state, now()],
    )?;
    Ok(())
}

pub fn clear_live_game(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM live_game", [])?;
    Ok(())
}

// ---------- Every possible commander ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct CommanderOption {
    pub oracle_id: String,
    pub name: String,
    pub color_identity: String,
    pub scryfall_id: String,
    pub art_url: Option<String>,
}

/// Replaces the offline list (done with the weekly `is:commander` refresh).
pub fn store_commander_options(conn: &mut Connection, list: &[CommanderOption]) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM commander_option", [])?;
    {
        let mut ins = tx.prepare(
            "INSERT OR REPLACE INTO commander_option (oracle_id, name, color_identity, scryfall_id, art_url) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for c in list {
            ins.execute(params![c.oracle_id, c.name, c.color_identity, c.scryfall_id, c.art_url])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Commanders whose name contains `query` (any case), names starting with it first.
pub fn find_commanders(conn: &Connection, query: &str, limit: i64) -> Result<Vec<CommanderOption>> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let like = format!("%{}%", q.replace('%', "").replace('_', ""));
    let start = format!("{}%", q.replace('%', "").replace('_', ""));
    let v = conn
        .prepare(
            "SELECT oracle_id, name, color_identity, scryfall_id, art_url FROM commander_option
             WHERE name LIKE ?1 ORDER BY name LIKE ?2 DESC, length(name), name LIMIT ?3",
        )?
        .query_map(params![like, start, limit], |r| {
            Ok(CommanderOption { oracle_id: r.get(0)?, name: r.get(1)?, color_identity: r.get(2)?, scryfall_id: r.get(3)?, art_url: r.get(4)? })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn deck(conn: &Connection, name: &str) -> i64 {
        conn.execute("INSERT INTO location (name, kind, created_at) VALUES (?1, 'deck', 0)", [name]).unwrap();
        let id = conn.last_insert_rowid();
        conn.execute("INSERT INTO deck (location_id) VALUES (?1)", [id]).unwrap();
        id
    }

    fn game(deck_id: Option<i64>, result: &str, players: i64, opponents: Vec<Opponent>, at: i64) -> GameInput {
        GameInput { id: None, deck_id, result: result.into(), players, opponents, played_at: at, turns: None, note: String::new() }
    }

    fn opp(profile: Option<&str>, name: &str, winner: bool) -> Opponent {
        Opponent { profile: profile.map(String::from), name: name.into(), commanders: vec![], winner }
    }

    #[test]
    fn profiles_and_their_record() {
        let conn = db::open_in_memory().unwrap();
        let me = save_profile(&conn, None, "Warren", true).unwrap();
        let tom = save_profile(&conn, None, " Tom ", false).unwrap();
        assert!(save_profile(&conn, None, "  ", false).is_err());
        let uid: String = conn.query_row("SELECT uid FROM profile WHERE id = ?1", [tom], |r| r.get(0)).unwrap();
        let d = deck(&conn, "Ratadrabik");
        save_game(&conn, &game(Some(d), "win", 4, vec![opp(Some(&uid), "Tom", false), opp(None, "Player 3", false)], 10)).unwrap();
        save_game(&conn, &game(Some(d), "loss", 4, vec![opp(Some(&uid), "Tom", true)], 20)).unwrap();
        let list = profiles(&conn).unwrap();
        assert_eq!(list[0].id, me, "own profile first");
        let t = list.iter().find(|p| p.id == tom).unwrap();
        assert_eq!((t.name.as_str(), t.games, t.wins, t.losses, t.their_wins), ("Tom", 2, 1, 1, 1));

        // Only one profile is Warren's.
        save_profile(&conn, Some(tom), "Tom", true).unwrap();
        let mine: i64 = conn.query_row("SELECT COUNT(*) FROM profile WHERE is_me", [], |r| r.get(0)).unwrap();
        assert_eq!(mine, 1);

        // A renamed profile shows its new name in old games; a deleted one keeps the stored name.
        save_profile(&conn, Some(tom), "Thomas", false).unwrap();
        assert_eq!(games(&conn).unwrap()[0].opponents[0].name, "Thomas");
        delete_profile(&conn, tom).unwrap();
        assert_eq!(games(&conn).unwrap()[0].opponents[0].name, "Tom");
    }

    #[test]
    fn a_team_wins_together() {
        let conn = db::open_in_memory().unwrap();
        let tom = save_profile(&conn, None, "Tom", false).unwrap();
        let uid: String = conn.query_row("SELECT uid FROM profile WHERE id = ?1", [tom], |r| r.get(0)).unwrap();
        // Won with Tom, then lost to Tom and his teammate.
        save_game(&conn, &game(None, "win", 4, vec![opp(Some(&uid), "Tom", true), opp(None, "P3", false), opp(None, "P4", false)], 1)).unwrap();
        save_game(&conn, &game(None, "loss", 4, vec![opp(Some(&uid), "Tom", true), opp(None, "P3", true), opp(None, "P4", false)], 2)).unwrap();
        let crowns: Vec<Vec<bool>> = games(&conn).unwrap().iter().map(|g| g.opponents.iter().map(|o| o.winner).collect()).collect();
        assert_eq!(crowns, vec![vec![true, true, false], vec![true, false, false]]);
        let p = profiles(&conn).unwrap().into_iter().find(|p| p.id == tom).unwrap();
        assert_eq!((p.games, p.wins, p.losses, p.their_wins), (2, 1, 1, 1), "the shared win is not a win against Warren");
    }

    #[test]
    fn an_opponents_commanders() {
        let conn = db::open_in_memory().unwrap();
        let tom = save_profile(&conn, None, "Tom", false).unwrap();
        let uid: String = conn.query_row("SELECT uid FROM profile WHERE id = ?1", [tom], |r| r.get(0)).unwrap();
        let with = |cmd: &[&str]| Opponent { profile: Some(uid.clone()), name: "Tom".into(), commanders: cmd.iter().map(|c| c.to_string()).collect(), winner: false };
        // Played: Krenko twice, Thrasios + Tymna once (in either order).
        save_game(&conn, &game(None, "win", 2, vec![with(&["krenko"])], 1)).unwrap();
        save_game(&conn, &game(None, "win", 2, vec![with(&["krenko"])], 2)).unwrap();
        save_game(&conn, &game(None, "win", 2, vec![with(&["tymna", "thrasios"])], 3)).unwrap();
        // Saved by hand: Atraxa, and Thrasios + Tymna (the same pair, not twice).
        set_profile_commanders(&conn, tom, &[vec!["atraxa".into()], vec!["tymna".into(), "thrasios".into()], vec![]], &[]).unwrap();
        let p = profiles(&conn).unwrap().into_iter().find(|p| p.id == tom).unwrap();
        let got: Vec<(Vec<String>, bool, i64)> =
            p.commanders.iter().map(|c| (c.commanders.iter().map(|r| r.oracle_id.clone()).collect(), c.saved, c.games)).collect();
        assert_eq!(
            got,
            vec![
                (vec!["thrasios".to_string(), "tymna".to_string()], true, 1),
                (vec!["atraxa".to_string()], true, 0),
                (vec!["krenko".to_string()], false, 2),
            ]
        );
        // Krenko came from logged games: hiding it takes it off the list.
        set_profile_commanders(&conn, tom, &[vec!["atraxa".into()]], &[vec!["krenko".into()]]).unwrap();
        let p = profiles(&conn).unwrap().into_iter().find(|p| p.id == tom).unwrap();
        let ids: Vec<String> = p.commanders.iter().map(|c| c.commanders.iter().map(|r| r.oracle_id.clone()).collect::<Vec<_>>().join("+")).collect();
        assert_eq!(ids, vec!["atraxa", "thrasios+tymna"], "the played pair stays, Krenko is hidden");
    }

    #[test]
    fn games_are_checked_and_listed_newest_first() {
        let conn = db::open_in_memory().unwrap();
        let a = deck(&conn, "Atraxa");
        let b = deck(&conn, "Teysa");
        assert!(save_game(&conn, &game(Some(a), "tie", 4, vec![], 1)).is_err());
        assert!(save_game(&conn, &game(Some(a), "win", 7, vec![], 1)).is_err());
        assert!(save_game(&conn, &game(Some(a), "win", 2, vec![opp(None, "1", false), opp(None, "2", false)], 1)).is_err());
        assert_eq!(game_defaults(&conn).unwrap(), GameDefaults { deck_id: None, players: 4 });

        save_game(&conn, &game(Some(a), "win", 4, vec![], 100)).unwrap();
        save_game(&conn, &game(Some(b), "loss", 3, vec![], 300)).unwrap();
        let id = save_game(&conn, &game(Some(a), "draw", 4, vec![], 200)).unwrap();
        let list = games(&conn).unwrap();
        assert_eq!(list.iter().map(|g| g.played_at).collect::<Vec<_>>(), vec![300, 200, 100]);
        assert_eq!(game_defaults(&conn).unwrap(), GameDefaults { deck_id: Some(b), players: 3 }, "from the latest game");
        assert_eq!(most_played(&conn).unwrap(), vec![(a, 2), (b, 1)]);

        let mut edit = game(Some(a), "loss", 5, vec![], 200);
        edit.id = Some(id);
        edit.note = "  Lost to a combo  ".into();
        save_game(&conn, &edit).unwrap();
        let g = games(&conn).unwrap().into_iter().find(|g| g.id == id).unwrap();
        assert_eq!((g.result.as_str(), g.players, g.note.as_str()), ("loss", 5, "Lost to a combo"));

        // A deleted deck: the game stays, with the name the deck had.
        conn.execute("DELETE FROM location WHERE id = ?1", [b]).unwrap();
        let g = &games(&conn).unwrap()[0];
        assert_eq!((g.deck_id, g.deck_name.as_str()), (None, "Teysa"));
        delete_game(&conn, id).unwrap();
        assert_eq!(games(&conn).unwrap().len(), 2);
    }

    #[test]
    fn live_game_survives_until_cleared() {
        let conn = db::open_in_memory().unwrap();
        assert!(live_game(&conn).unwrap().is_none());
        assert!(save_live_game(&conn, "not json").is_err());
        save_live_game(&conn, r#"{"turn":1}"#).unwrap();
        save_live_game(&conn, r#"{"turn":2}"#).unwrap();
        assert_eq!(live_game(&conn).unwrap().unwrap().0, r#"{"turn":2}"#);
        clear_live_game(&conn).unwrap();
        assert!(live_game(&conn).unwrap().is_none());
    }

    #[test]
    fn commander_list_search_and_art() {
        let mut conn = db::open_in_memory().unwrap();
        let c = |o: &str, n: &str, id: &str| CommanderOption {
            oracle_id: o.into(),
            name: n.into(),
            color_identity: "B".into(),
            scryfall_id: id.into(),
            art_url: Some(format!("https://cards.scryfall.io/art_crop/{id}.jpg")),
        };
        store_commander_options(&mut conn, &[c("o1", "Sheoldred, the Apocalypse", "s1"), c("o2", "Ratadrabik of Urborg", "s2"), c("o3", "Old Rutstein", "s3")]).unwrap();
        fn names_in(conn: &Connection, q: &str) -> Vec<String> {
            find_commanders(conn, q, 10).unwrap().into_iter().map(|c| c.name).collect()
        }
        let names = |q: &str| names_in(&conn, q);
        assert_eq!(names("rat"), vec!["Ratadrabik of Urborg"]);
        assert_eq!(names("o"), vec!["Old Rutstein", "Ratadrabik of Urborg", "Sheoldred, the Apocalypse"], "starts-with first");
        assert!(names(" ").is_empty());
        assert_eq!(commander_ref(&conn, "o2").unwrap().scryfall_id.as_deref(), Some("s2"));
        // Its art can be fetched although the printing is not in the collection.
        let url = db::image_url(&conn, "s2", db::ImageSize::ArtCrop, false).unwrap();
        assert_eq!(url.as_deref(), Some("https://cards.scryfall.io/art_crop/s2.jpg"));
        assert_eq!(db::image_url(&conn, "s2", db::ImageSize::Normal, false).unwrap(), None);
        // Replaced as a whole.
        store_commander_options(&mut conn, &[c("o1", "Sheoldred, the Apocalypse", "s1")]).unwrap();
        assert!(names_in(&conn, "rat").is_empty());
    }
}
