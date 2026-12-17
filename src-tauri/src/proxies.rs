//! The proxy list (phase 8): cards and tokens waiting to be printed, and the PDF sheet.
//!
//! Each entry is one of:
//! - `card`: a card printing, printed as Scryfall's picture (both faces for double-faced cards);
//! - `token`: an official token (from a card's list of related tokens), printed the same way;
//! - `zombie_copy`: a Ratadrabik of Urborg copy of a legendary creature: drawn in the app's frame,
//!   not legendary, a 2/2 black Zombie in addition to its other colours and types;
//! - `copy_token`: a plain copy token of a card, drawn in the same frame.
//!
//! Entries you tick are printed; the others wait in the list.

use crate::i18n::{tr};
use crate::db::{self, ImageSize};
use crate::decks::{self, Status};
use crate::error::{Error, Result};
use crate::pdf::{self, Cell, TokenFrame};
use crate::scryfall::Identifier;
use crate::{images, AppState};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::sync::Arc;

pub const KINDS: [&str; 4] = ["card", "token", "zombie_copy", "copy_token"];
/// Languages Scryfall prints cards in (its codes).
pub const LANGS: [&str; 11] = ["en", "fr", "de", "it", "es", "pt", "ja", "ko", "ru", "zhs", "zht"];
const RATADRABIK: &str = "Ratadrabik of Urborg";

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: i64,
    pub kind: String,
    pub scryfall_id: String,
    pub name: String,
    pub set_code: String,
    pub collector_number: String,
    pub qty: i64,
    pub lang: String,
    pub deck_id: Option<i64>,
    pub deck_name: Option<String>,
    pub selected: bool,
    /// Sheet positions one copy takes (2 for a double-faced card or token).
    pub faces: i64,
}

pub fn list(conn: &Connection) -> Result<Vec<Entry>> {
    let mut st = conn.prepare(
        "SELECT e.id, e.kind, e.scryfall_id, c.name, p.set_code, p.collector_number, e.qty, e.lang,
                e.deck_id, l.name, e.selected, p.back_png IS NOT NULL
         FROM proxy_entry e
         JOIN printing p ON p.scryfall_id = e.scryfall_id
         JOIN card c ON c.oracle_id = p.oracle_id
         LEFT JOIN location l ON l.id = e.deck_id
         ORDER BY e.added_at, e.id",
    )?;
    let rows = st
        .query_map([], |r| {
            let kind: String = r.get(1)?;
            let two_sided: bool = r.get(11)?;
            Ok(Entry {
                id: r.get(0)?,
                faces: if two_sided && matches!(kind.as_str(), "card" | "token") { 2 } else { 1 },
                kind,
                scryfall_id: r.get(2)?,
                name: r.get(3)?,
                set_code: r.get(4)?,
                collector_number: r.get(5)?,
                qty: r.get(6)?,
                lang: r.get(7)?,
                deck_id: r.get(8)?,
                deck_name: r.get(9)?,
                selected: r.get(10)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(rows)
}

/// Adds `qty` to the list, merged with an entry for the same thing, deck and language.
pub fn add(conn: &Connection, kind: &str, scryfall_id: &str, qty: i64, deck_id: Option<i64>, lang: &str) -> Result<()> {
    if !KINDS.contains(&kind) {
        return Err(Error::Other(format!("unknown proxy kind {kind}")));
    }
    let lang = if LANGS.contains(&lang) { lang } else { "en" };
    let existing: Option<i64> = conn
        .query_row(
            "SELECT id FROM proxy_entry WHERE kind = ?1 AND scryfall_id = ?2 AND deck_id IS ?3 AND lang = ?4",
            params![kind, scryfall_id, deck_id, lang],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => conn.execute("UPDATE proxy_entry SET qty = qty + ?1, selected = 1 WHERE id = ?2", params![qty.max(1), id])?,
        None => conn.execute(
            "INSERT INTO proxy_entry (kind, scryfall_id, qty, lang, deck_id, selected, added_at) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
            params![kind, scryfall_id, qty.max(1), lang, deck_id, db::now()],
        )?,
    };
    Ok(())
}

/// Changes an entry; `None` leaves a field as it is.
pub fn update(conn: &Connection, id: i64, qty: Option<i64>, selected: Option<bool>, lang: Option<&str>) -> Result<()> {
    if let Some(q) = qty {
        conn.execute("UPDATE proxy_entry SET qty = ?1 WHERE id = ?2", params![q.max(1), id])?;
    }
    if let Some(s) = selected {
        conn.execute("UPDATE proxy_entry SET selected = ?1 WHERE id = ?2", params![s, id])?;
    }
    if let Some(l) = lang.filter(|l| LANGS.contains(l)) {
        conn.execute("UPDATE proxy_entry SET lang = ?1 WHERE id = ?2", params![l, id])?;
    }
    Ok(())
}

pub fn remove(conn: &Connection, ids: &[i64]) -> Result<()> {
    for id in ids {
        conn.execute("DELETE FROM proxy_entry WHERE id = ?1", [id])?;
    }
    Ok(())
}

pub fn select_all(conn: &Connection, selected: bool) -> Result<()> {
    conn.execute("UPDATE proxy_entry SET selected = ?1 WHERE selected != ?1", [selected])?;
    Ok(())
}

/// Adds every card of a deck that is missing (no copy anywhere, no proxy in the deck).
/// Returns how many cards were added.
pub fn add_missing(conn: &Connection, deck_id: i64, lang: &str) -> Result<i64> {
    let view = decks::deck_view(conn, deck_id)?;
    let mut n = 0;
    for s in view.slots.iter().filter(|s| s.board != "maybe" && s.status == Status::Missing && !s.type_line.starts_with("Basic ")) {
        let qty = (s.qty - s.here - s.proxies).max(1);
        add(conn, "card", &s.scryfall_id, qty, Some(deck_id), lang)?;
        n += qty;
    }
    Ok(n)
}

/// True when Ratadrabik of Urborg leads the deck.
pub fn is_ratadrabik_deck(conn: &Connection, deck_id: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM deck_slot s JOIN card c ON c.oracle_id = s.oracle_id
                        WHERE s.deck_id = ?1 AND s.board = 'commander' AND c.name = ?2)",
        params![deck_id, RATADRABIK],
        |r| r.get(0),
    )?)
}

/// Adds a Zombie copy of each other legendary creature in the deck (one each). Returns how many.
pub fn add_zombie_copies(conn: &Connection, deck_id: i64) -> Result<i64> {
    let view = decks::deck_view(conn, deck_id)?;
    let mut n = 0;
    for s in view.slots.iter().filter(|s| {
        s.board != "maybe" && s.name != RATADRABIK && {
            let front = s.type_line.split(" // ").next().unwrap_or("");
            front.contains("Legendary") && front.contains("Creature")
        }
    }) {
        add(conn, "zombie_copy", &s.scryfall_id, 1, Some(deck_id), "en")?;
        n += 1;
    }
    Ok(n)
}

/// A copy token's type line: "Token" in front; for a Ratadrabik copy, no "Legendary" and
/// "Zombie" added to the subtypes. "Legendary Creature — Human Wizard" →
/// "Token Creature — Zombie Human Wizard".
pub fn copy_type_line(type_line: &str, zombie: bool) -> String {
    let front = type_line.split(" // ").next().unwrap_or(type_line);
    let (left, right) = match front.split_once(" — ") {
        Some((l, r)) => (l, r),
        None => (front, ""),
    };
    let mut types: Vec<&str> = left.split_whitespace().filter(|t| *t != "Token").collect();
    if zombie {
        types.retain(|t| *t != "Legendary");
    }
    let mut subs: Vec<&str> = right.split_whitespace().collect();
    if zombie && !subs.contains(&"Zombie") {
        subs.insert(0, "Zombie");
    }
    let mut out = format!("Token {}", types.join(" "));
    if !subs.is_empty() {
        out.push_str(" — ");
        out.push_str(&subs.join(" "));
    }
    out
}

/// What the interface needs to draw a copy token (see `src/lib/tokenCard.ts`).
#[derive(Debug, Serialize)]
pub struct TokenCard {
    pub name: String,
    pub mana_cost: String,
    pub type_line: String,
    pub text: String,
    pub pt: String,
    /// The token's colours (WUBRG order), black included for a Zombie copy.
    pub colors: String,
    /// The original card's colours.
    pub base_colors: String,
    pub zombie: bool,
    pub artist: Option<String>,
}

pub fn token_card(conn: &Connection, scryfall_id: &str, zombie: bool) -> Result<TokenCard> {
    let (f, base) = frame_and_base(conn, scryfall_id, zombie)?;
    Ok(TokenCard {
        name: f.name,
        mana_cost: f.mana_cost,
        type_line: f.type_line,
        text: f.text,
        pt: f.pt,
        colors: f.colors,
        base_colors: base,
        zombie,
        artist: f.artist,
    })
}

/// Only kinds and IDs that make a safe file name.
pub fn valid_token_key(kind: &str, id: &str) -> bool {
    matches!(kind, "zombie_copy" | "copy_token") && id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

#[cfg(test)]
fn frame_for(conn: &Connection, scryfall_id: &str, zombie: bool) -> Result<TokenFrame> {
    Ok(frame_and_base(conn, scryfall_id, zombie)?.0)
}

/// What a copy token shows, read from the card, and the card's own colours.
fn frame_and_base(conn: &Connection, scryfall_id: &str, zombie: bool) -> Result<(TokenFrame, String)> {
    let (name, mana_cost, type_line, text, power, toughness, colors, faces, artist): (
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        String,
        Option<String>,
    ) = conn.query_row(
        "SELECT c.name, c.mana_cost, c.type_line, c.oracle_text, c.power, c.toughness, c.colors, c.faces, p.artist
         FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
        [scryfall_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
    )?;
    // Double-faced cards: the copy is of the front face.
    let front: Option<crate::scryfall::model::Face> =
        serde_json::from_str::<Vec<crate::scryfall::model::Face>>(&faces).ok().and_then(|f| f.into_iter().next());
    let pick = |own: Option<String>, face: Option<String>| own.filter(|s| !s.is_empty()).or(face).unwrap_or_default();
    let (name, mana_cost, text, power, toughness, colors) = match &front {
        Some(f) if name.contains(" // ") => (
            f.name.clone(),
            f.mana_cost.clone().unwrap_or_default(),
            f.oracle_text.clone().unwrap_or_default(),
            f.power.clone(),
            f.toughness.clone(),
            f.colors.clone().unwrap_or(colors),
        ),
        _ => (
            name,
            mana_cost.unwrap_or_default(),
            pick(text, front.as_ref().and_then(|f| f.oracle_text.clone())),
            power,
            toughness,
            colors,
        ),
    };
    let order = |c: char| "WUBRG".find(c).unwrap_or(9);
    let mut base: Vec<char> = colors.chars().collect();
    base.sort_by_key(|c| order(*c));
    let base: String = base.into_iter().collect();
    let mut colors = colors;
    if zombie && !colors.contains('B') {
        colors.push('B');
    }
    let mut cs: Vec<char> = colors.chars().collect();
    cs.sort_by_key(|c| order(*c));
    let pt = if zombie {
        "2/2".to_string()
    } else {
        match (power, toughness) {
            (Some(p), Some(t)) => format!("{p}/{t}"),
            _ => String::new(),
        }
    };
    Ok((TokenFrame {
        name,
        mana_cost,
        type_line: copy_type_line(&type_line, zombie),
        text,
        pt,
        colors: cs.into_iter().collect(),
        artist,
        art: None,
    }, base))
}

fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, Connection>> {
    state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))
}

/// The printing to print for a card in a language: the same set and number in that language
/// when Scryfall has it (fetched once, then kept), else the original.
async fn in_language(state: &AppState, scryfall_id: &str, lang: &str) -> Result<String> {
    let (set, number, current): (String, String, String) = lock(state)?.query_row(
        "SELECT set_code, collector_number, lang FROM printing WHERE scryfall_id = ?1",
        [scryfall_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    if current == lang {
        return Ok(scryfall_id.to_string());
    }
    let known: Option<String> = lock(state)?
        .query_row(
            "SELECT scryfall_id FROM printing WHERE set_code = ?1 AND collector_number = ?2 AND lang = ?3",
            params![set, number, lang],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = known {
        return Ok(id);
    }
    match state.scryfall.printing_in_lang(&set, &number, lang).await? {
        Some((card, raw)) if card.image_uris.is_some() || card.card_faces.is_some() => {
            let id = card.id.clone();
            db::store_cards(&mut *lock(state)?, &[(card, raw)])?;
            Ok(id)
        }
        _ => Ok(scryfall_id.to_string()),
    }
}

/// Makes sure a token's printing is stored (tokens are only fetched when first needed).
pub async fn ensure_printing(state: &AppState, scryfall_id: &str) -> Result<()> {
    if crate::library::has_printing(&*lock(state)?, scryfall_id)? {
        return Ok(());
    }
    let lookup = state.scryfall.collection(&[Identifier::Id { id: scryfall_id.to_string() }]).await?;
    if lookup.cards.is_empty() {
        return Err(Error::Other(tr("Scryfall does not know this token", "Scryfall ne connaît pas ce jeton").into()));
    }
    db::store_cards(&mut *lock(state)?, &lookup.cards)?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Sheet {
    pub cards: usize,
    pub pages: usize,
    /// Entries printed (to remove from the list afterwards if wanted).
    pub entry_ids: Vec<i64>,
    /// Cards printed in English because Scryfall has no printing in the chosen language.
    pub fallback_english: Vec<String>,
}

/// Builds the PDF of the ticked entries.
pub async fn sheet(state: &AppState) -> Result<(Vec<u8>, Sheet)> {
    let entries: Vec<Entry> = list(&*lock(state)?)?.into_iter().filter(|e| e.selected).collect();
    if entries.is_empty() {
        return Err(Error::Other(tr("tick at least one entry to print", "cocher au moins une ligne à imprimer").into()));
    }
    let mut cells = Vec::new();
    let mut fallback = Vec::new();
    let png = |id: String, back: bool| async move {
        let bytes = images::get(state, &id, ImageSize::Png, back).await?;
        Ok::<_, Error>(Cell::Image { key: format!("{id}{}", if back { "/back" } else { "" }), png: Arc::new(bytes) })
    };
    for e in &entries {
        match e.kind.as_str() {
            "card" | "token" => {
                let id = if e.kind == "card" && e.lang != "en" {
                    let id = in_language(state, &e.scryfall_id, &e.lang).await?;
                    let got: String = lock(state)?.query_row("SELECT lang FROM printing WHERE scryfall_id = ?1", [&id], |r| r.get(0))?;
                    if got != e.lang && !fallback.contains(&e.name) {
                        fallback.push(e.name.clone());
                    }
                    id
                } else {
                    e.scryfall_id.clone()
                };
                let has_back: bool =
                    lock(state)?.query_row("SELECT back_png IS NOT NULL FROM printing WHERE scryfall_id = ?1", [&id], |r| r.get(0))?;
                for _ in 0..e.qty {
                    cells.push(png(id.clone(), false).await?);
                    if has_back {
                        cells.push(png(id.clone(), true).await?);
                    }
                }
            }
            _ => {
                // The picture the interface drew (see tokenCard.ts); the plain PDF frame otherwise.
                if let Ok(bytes) = std::fs::read(state.images.token_path(&e.kind, &e.scryfall_id)) {
                    let png = Arc::new(bytes);
                    for _ in 0..e.qty {
                        cells.push(Cell::Image { key: format!("{}/{}", e.kind, e.scryfall_id), png: png.clone() });
                    }
                    continue;
                }
                let mut frame = frame_and_base(&*lock(state)?, &e.scryfall_id, e.kind == "zombie_copy")?.0;
                if let Ok(art) = images::get(state, &e.scryfall_id, ImageSize::ArtCrop, false).await {
                    frame.art = Some((format!("art/{}", e.scryfall_id), Arc::new(art)));
                }
                let frame = Arc::new(frame);
                for _ in 0..e.qty {
                    cells.push(Cell::Frame(Box::new(clone_frame(&frame))));
                }
            }
        }
    }
    let cards = cells.len();
    let bytes = tauri::async_runtime::spawn_blocking(move || pdf::build(&cells))
        .await
        .map_err(|e| Error::Other(e.to_string()))?
        .map_err(Error::Other)?;
    Ok((
        bytes,
        Sheet { cards, pages: cards.div_ceil(pdf::PER_PAGE), entry_ids: entries.iter().map(|e| e.id).collect(), fallback_english: fallback },
    ))
}

fn clone_frame(f: &TokenFrame) -> TokenFrame {
    TokenFrame {
        name: f.name.clone(),
        mana_cost: f.mana_cost.clone(),
        type_line: f.type_line.clone(),
        text: f.text.clone(),
        pt: f.pt.clone(),
        colors: f.colors.clone(),
        artist: f.artist.clone(),
        art: f.art.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::{Board, DeckLine};
    use crate::library;

    fn card(conn: &Connection, oracle: &str, name: &str, type_line: &str, text: &str, colors: &str) {
        conn.execute(
            "INSERT INTO card (oracle_id, name, layout, mana_cost, cmc, type_line, oracle_text, colors, color_identity,
                produced_mana, keywords, game_changer, faces, tokens, power, toughness, updated_at)
             VALUES (?1, ?2, 'normal', '{3}{B}', 4, ?3, ?4, ?5, ?5, '', '[]', 0, '[]', '[]', '4', '5', 0)",
            params![oracle, name, type_line, text, colors],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO printing (scryfall_id, oracle_id, set_code, set_name, collector_number, rarity, lang, artist, raw, updated_at)
             VALUES (?1, ?2, 'S', 'S', '1', 'rare', 'en', 'An Artist', '{}', 0)",
            params![format!("p-{oracle}"), oracle],
        )
        .unwrap();
    }

    fn line(name: &str, board: Board) -> DeckLine {
        DeckLine { line: 1, qty: 1, name: name.into(), set: None, collector_number: None, finish: "normal".into(), board }
    }

    #[test]
    fn type_lines() {
        assert_eq!(copy_type_line("Legendary Creature — Human Wizard", true), "Token Creature — Zombie Human Wizard");
        assert_eq!(copy_type_line("Legendary Artifact Creature — Zombie Golem", true), "Token Artifact Creature — Zombie Golem");
        assert_eq!(copy_type_line("Legendary Creature — Elf // Legendary Planeswalker — Nissa", true), "Token Creature — Zombie Elf");
        assert_eq!(copy_type_line("Legendary Creature — Human Wizard", false), "Token Legendary Creature — Human Wizard");
        assert_eq!(copy_type_line("Artifact", false), "Token Artifact");
    }

    #[test]
    fn list_and_ratadrabik() {
        let mut conn = db::open_in_memory().unwrap();
        card(&conn, "rata", RATADRABIK, "Legendary Creature — Zombie Wizard", "Vigilance", "B");
        card(&conn, "gis", "Gisa, the Hellraiser", "Legendary Creature — Human Warlock", "Ward—Pay 4 life.", "B");
        card(&conn, "sol", "Sol Ring", "Artifact", "{T}: Add {C}{C}.", "");
        let deck = library::replace_deck(
            &mut conn,
            "Rata",
            &[
                (line(RATADRABIK, Board::Commander), "p-rata".into()),
                (line("Gisa", Board::Main), "p-gis".into()),
                (line("Sol Ring", Board::Main), "p-sol".into()),
            ],
        )
        .unwrap();
        assert!(is_ratadrabik_deck(&conn, deck).unwrap());

        // Only Gisa is another legendary creature.
        assert_eq!(add_zombie_copies(&conn, deck).unwrap(), 1);
        add(&conn, "card", "p-sol", 1, None, "fr").unwrap();
        add(&conn, "card", "p-sol", 2, None, "fr").unwrap();
        let l = list(&conn).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[1].qty, l[1].lang.as_str(), l[0].kind.as_str()), (3, "fr", "zombie_copy"));

        let f = frame_for(&conn, "p-gis", true).unwrap();
        assert_eq!((f.type_line.as_str(), f.pt.as_str(), f.colors.as_str()), ("Token Creature — Zombie Human Warlock", "2/2", "B"));
        let f = frame_for(&conn, "p-sol", false).unwrap();
        assert_eq!((f.type_line.as_str(), f.pt.as_str(), f.artist.as_deref()), ("Token Artifact", "4/5", Some("An Artist")));

        update(&conn, l[1].id, Some(1), Some(false), Some("de")).unwrap();
        let l = list(&conn).unwrap();
        assert_eq!((l[1].qty, l[1].selected, l[1].lang.as_str()), (1, false, "de"));
        remove(&conn, &[l[0].id]).unwrap();
        assert_eq!(list(&conn).unwrap().len(), 1);
    }
}
