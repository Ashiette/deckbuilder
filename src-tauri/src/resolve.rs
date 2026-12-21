//! Matching imported lines to Scryfall printings.
//! The database is checked first; only what it does not know is asked from Scryfall,
//! and the answers are stored, so a second preview or the final import needs no network.

use crate::db;
use crate::error::{Error, Result};
use crate::library;
use crate::scryfall::Identifier;
use crate::AppState;

/// How an imported line names its card.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    Id(String),
    SetNumber { set: String, number: String, name: String },
    Name(String),
}

fn lookup_local(conn: &rusqlite::Connection, w: &Want) -> Result<Option<String>> {
    match w {
        Want::Id(id) => Ok(library::has_printing(conn, id)?.then(|| id.clone())),
        Want::SetNumber { set, number, .. } => library::printing_by_set_number(conn, set, number),
        Want::Name(name) => library::printing_by_name(conn, name),
    }
}

fn local_pass(state: &AppState, wants: &[Want], found: &mut [Option<String>]) -> Result<()> {
    let conn = state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))?;
    for (w, f) in wants.iter().zip(found.iter_mut()) {
        if f.is_none() {
            *f = lookup_local(&conn, w)?;
        }
    }
    Ok(())
}

async fn fetch(state: &AppState, ids: Vec<Identifier>) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let lookup = state.scryfall.collection(&ids).await?;
    let mut conn = state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))?;
    db::store_cards(&mut conn, &lookup.cards)?;
    Ok(())
}

/// Returns the matched Scryfall ID for each wanted card (None when nothing matches).
///
/// 1. Database. 2. Scryfall, as asked. 3. For what is still missing, a looser second try:
/// a set/number line is tried by its name, and "Front // Back" by its front name.
pub async fn resolve(state: &AppState, wants: &[Want]) -> Result<Vec<Option<String>>> {
    let mut found: Vec<Option<String>> = vec![None; wants.len()];
    local_pass(state, wants, &mut found)?;

    let first: Vec<Identifier> = wants
        .iter()
        .zip(&found)
        .filter(|(_, f)| f.is_none())
        .map(|(w, _)| match w {
            Want::Id(id) => Identifier::Id { id: id.clone() },
            Want::SetNumber { set, number, .. } => {
                Identifier::SetNumber { set: set.to_lowercase(), collector_number: number.clone() }
            }
            Want::Name(n) => Identifier::Name { name: n.clone() },
        })
        .collect();
    fetch(state, first).await?;
    local_pass(state, wants, &mut found)?;

    // Looser second try.
    let mut fallback: Vec<Want> = wants.to_vec();
    let mut second = Vec::new();
    for (i, w) in wants.iter().enumerate() {
        if found[i].is_some() {
            continue;
        }
        let name = match w {
            Want::SetNumber { name, .. } => Some(name.clone()),
            Want::Name(n) => n.split_once(" // ").map(|(front, _)| front.to_string()),
            Want::Id(_) => None,
        };
        if let Some(n) = name {
            second.push(Identifier::Name { name: n.clone() });
            fallback[i] = Want::Name(n);
        }
    }
    if !second.is_empty() {
        fetch(state, second).await?;
        local_pass(state, &fallback, &mut found)?;
    }

    // Last try, one name at a time: Scryfall's spelling-tolerant search ("Sakura Tribe Elder",
    // "Atraxa Praetors Voice"). Kept to a few names, each one being a call of its own.
    let left: Vec<usize> = (0..wants.len()).filter(|&i| found[i].is_none()).take(FUZZY_MAX).collect();
    for i in left {
        let name = match &fallback[i] {
            Want::Name(n) => n.clone(),
            _ => continue,
        };
        if let Some(card) = state.scryfall.named_fuzzy(&name).await? {
            if crate::scryfall::is_game_card(&card.0) {
                let mut conn = state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))?;
                db::store_cards(&mut conn, std::slice::from_ref(&card))?;
                found[i] = Some(card.0.id.clone());
            }
        }
    }
    Ok(found)
}

/// Names tried one by one with Scryfall's fuzzy search, at most.
const FUZZY_MAX: usize = 25;
