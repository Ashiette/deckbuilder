//! Commands the interface can call with `invoke("name", { ... })`.

use crate::db::{self, ImageSize, PrintingSummary};
use crate::error::{Error, Result};
use crate::scryfall::{identifier_from_line, Identifier};
use crate::{images, AppState};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

type AppStateRef<'a> = State<'a, Arc<AppState>>;

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    /// True only when the app was built with `--features sync`.
    sync_enabled: bool,
    /// "linux", "android", ...
    platform: &'static str,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        sync_enabled: cfg!(feature = "sync"),
        platform: std::env::consts::OS,
    }
}

#[derive(Serialize)]
pub struct LookupResult {
    found: Vec<PrintingSummary>,
    /// The lines Scryfall could not match.
    not_found: Vec<String>,
    /// Thumbnails that could not be downloaded.
    missing_images: usize,
}

/// Looks up cards typed one per line (a card name or a Scryfall ID),
/// stores them and downloads their thumbnails.
#[tauri::command]
pub async fn lookup_cards(state: AppStateRef<'_>, lines: Vec<String>) -> Result<LookupResult> {
    let ids: Vec<Identifier> = lines.iter().filter_map(|l| identifier_from_line(l)).collect();
    let lookup = state.scryfall.collection(&ids).await?;
    let found_ids: Vec<String> = lookup.cards.iter().map(|(c, _)| c.id.clone()).collect();
    let found = {
        let mut conn = lock(&state)?;
        db::store_cards(&mut conn, &lookup.cards)?;
        db::printing_summaries(&conn, &found_ids)?
    };
    let missing_images = images::prefetch(&state, found_ids, ImageSize::Small).await;
    let not_found = lookup
        .not_found
        .iter()
        .map(|v| {
            v.get("name")
                .or_else(|| v.get("id"))
                .and_then(|x| x.as_str())
                .map(String::from)
                .unwrap_or_else(|| v.to_string())
        })
        .collect();
    Ok(LookupResult { found, not_found, missing_images })
}

#[derive(Serialize)]
pub struct LibraryStats {
    cards: i64,
    printings: i64,
    image_files: u64,
    image_megabytes: f64,
}

#[tauri::command]
pub fn library_stats(state: AppStateRef<'_>) -> Result<LibraryStats> {
    let counts = db::counts(&*lock(&state)?)?;
    let (bytes, files) = state.images.usage();
    Ok(LibraryStats {
        cards: counts.cards,
        printings: counts.printings,
        image_files: files,
        image_megabytes: (bytes as f64 / 1_048_576.0 * 10.0).round() / 10.0,
    })
}

#[derive(Serialize)]
pub struct RefreshResult {
    checked: usize,
    updated: usize,
    not_found: usize,
}

/// Fetches again the data (rules text, prices...) of printings older than `max_age_days`.
/// 0 refreshes everything.
#[tauri::command]
pub async fn refresh_card_data(state: AppStateRef<'_>, max_age_days: u32) -> Result<RefreshResult> {
    let stale = db::stale_printings(&*lock(&state)?, max_age_days as i64 * 86_400 - 1)?;
    let ids: Vec<Identifier> = stale.iter().map(|id| Identifier::Id { id: id.clone() }).collect();
    let lookup = state.scryfall.collection(&ids).await?;
    let updated = db::store_cards(&mut *lock(&state)?, &lookup.cards)?;
    Ok(RefreshResult { checked: stale.len(), updated, not_found: lookup.not_found.len() })
}

fn lock<'a>(state: &'a AppState) -> Result<std::sync::MutexGuard<'a, rusqlite::Connection>> {
    state.db.lock().map_err(|_| Error::Other("database lock poisoned".into()))
}

// ---------- Import (phase 3) ----------

use crate::import::{self, DeckLine};
use crate::library::{self, BoxDiff, DeckDecision, LocationSummary, SharedCard};
use crate::resolve::{resolve, Want};

#[derive(Serialize)]
pub struct BoxPreview {
    name: String,
    /// True when a box with this name exists and will be replaced.
    exists: bool,
    total_cards: i64,
    rows: usize,
    diff: BoxDiff,
    /// CSV rows Scryfall does not know (they will be skipped).
    unknown: Vec<String>,
    /// Lines that could not be read.
    errors: Vec<String>,
}

/// Reads a binder CSV and fetches the printings the database lacks, without changing the box yet.
async fn read_box(state: &AppState, text: &str) -> Result<(Vec<import::CsvRow>, Vec<String>, Vec<String>)> {
    let file = import::parse_csv(text).map_err(Error::Other)?;
    let wants: Vec<Want> = file.rows.iter().map(|r| Want::Id(r.scryfall_id.clone())).collect();
    let found = resolve(state, &wants).await?;
    let unknown = file
        .rows
        .iter()
        .zip(&found)
        .filter(|(_, f)| f.is_none())
        .map(|(r, _)| format!("line {}: {}", r.line, r.name))
        .collect();
    Ok((file.rows, unknown, file.errors))
}

#[tauri::command]
pub async fn preview_box_import(state: AppStateRef<'_>, name: String, text: String) -> Result<BoxPreview> {
    let name = library::clean_name(&name)?;
    let (rows, unknown, errors) = read_box(&state, &text).await?;
    let conn = lock(&state)?;
    Ok(BoxPreview {
        exists: library::location_id(&conn, "box", &name)?.is_some(),
        total_cards: rows.iter().map(|r| r.qty).sum(),
        rows: rows.len(),
        diff: library::diff_box(&conn, &name, &rows)?,
        name,
        unknown,
        errors,
    })
}

#[tauri::command]
pub async fn apply_box_import(state: AppStateRef<'_>, name: String, text: String) -> Result<Vec<LocationSummary>> {
    let name = library::clean_name(&name)?;
    let (rows, _, _) = read_box(&state, &text).await?;
    let ids: Vec<String> = rows.iter().map(|r| r.scryfall_id.clone()).collect();
    let list = {
        let mut conn = lock(&state)?;
        library::replace_box(&mut conn, &name, &rows)?;
        library::list_locations(&conn)?
    };
    prefetch_later(&state, ids);
    Ok(list)
}

#[derive(Serialize)]
pub struct DeckPreview {
    name: String,
    exists: bool,
    total_cards: i64,
    commanders: Vec<String>,
    /// Lines no card could be matched to (they will be left out).
    unmatched: Vec<String>,
    errors: Vec<String>,
}

async fn read_deck(state: &AppState, text: &str) -> Result<(Vec<(DeckLine, String)>, Vec<String>, Vec<String>)> {
    let file = import::parse_deck(text);
    let wants: Vec<Want> = file
        .lines
        .iter()
        .map(|l| match (&l.set, &l.collector_number) {
            (Some(set), Some(number)) => Want::SetNumber { set: set.clone(), number: number.clone(), name: l.name.clone() },
            _ => Want::Name(l.name.clone()),
        })
        .collect();
    let found = resolve(state, &wants).await?;
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    for (l, f) in file.lines.into_iter().zip(found) {
        match f {
            Some(id) => matched.push((l, id)),
            None => unmatched.push(format!("line {}: {}", l.line, l.name)),
        }
    }
    Ok((matched, unmatched, file.errors))
}

#[tauri::command]
pub async fn preview_deck_import(state: AppStateRef<'_>, name: String, text: String) -> Result<DeckPreview> {
    let name = library::clean_name(&name)?;
    let (matched, unmatched, errors) = read_deck(&state, &text).await?;
    let conn = lock(&state)?;
    let mut commanders = Vec::new();
    for (_, id) in matched.iter().filter(|(l, _)| l.board == import::Board::Commander) {
        let n: String = conn.query_row(
            "SELECT c.name FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        commanders.push(n);
    }
    Ok(DeckPreview {
        exists: library::location_id(&conn, "deck", &name)?.is_some(),
        total_cards: matched.iter().map(|(l, _)| l.qty).sum(),
        commanders,
        unmatched,
        errors,
        name,
    })
}

#[tauri::command]
pub async fn apply_deck_import(state: AppStateRef<'_>, name: String, text: String) -> Result<Vec<LocationSummary>> {
    let name = library::clean_name(&name)?;
    let (matched, _, _) = read_deck(&state, &text).await?;
    let ids: Vec<String> = matched.iter().map(|(_, id)| id.clone()).collect();
    let list = {
        let mut conn = lock(&state)?;
        library::replace_deck(&mut conn, &name, &matched)?;
        library::list_locations(&conn)?
    };
    prefetch_later(&state, ids);
    Ok(list)
}

/// Downloads thumbnails in the background, so the import returns at once.
fn prefetch_later(state: &Arc<AppState>, ids: Vec<String>) {
    let state = state.clone();
    tauri::async_runtime::spawn(async move {
        images::prefetch(&state, ids, ImageSize::Small).await;
    });
}

#[tauri::command]
pub fn list_locations(state: AppStateRef<'_>) -> Result<Vec<LocationSummary>> {
    library::list_locations(&*lock(&state)?)
}

#[tauri::command]
pub fn delete_location(state: AppStateRef<'_>, id: i64) -> Result<Vec<LocationSummary>> {
    let conn = lock(&state)?;
    library::delete_location(&conn, id)?;
    library::list_locations(&conn)
}

#[tauri::command]
pub fn shared_cards(state: AppStateRef<'_>) -> Result<Vec<SharedCard>> {
    library::shared_cards(&*lock(&state)?)
}

#[tauri::command]
pub fn resolve_shared_card(state: AppStateRef<'_>, oracle_id: String, decisions: Vec<DeckDecision>) -> Result<()> {
    library::resolve_shared(&mut *lock(&state)?, &oracle_id, &decisions)
}

// ---------- Collection (phase 4) ----------

use crate::collection::{self, CardDetail, CollectionEntry};

#[tauri::command]
pub fn collection_entries(state: AppStateRef<'_>, include_decks: bool) -> Result<Vec<CollectionEntry>> {
    collection::collection(&*lock(&state)?, include_decks)
}

#[tauri::command]
pub fn card_detail(state: AppStateRef<'_>, oracle_id: String) -> Result<CardDetail> {
    collection::card_detail(&*lock(&state)?, &oracle_id)
}

// ---------- Decks (phase 5) ----------

use crate::decks::{self, DeckTile, DeckView, MoveResult, Place, RemoveResult};

#[tauri::command]
pub fn deck_tiles(state: AppStateRef<'_>) -> Result<Vec<DeckTile>> {
    decks::deck_tiles(&*lock(&state)?)
}

#[tauri::command]
pub fn deck_view(state: AppStateRef<'_>, deck_id: i64) -> Result<DeckView> {
    decks::deck_view(&*lock(&state)?, deck_id)
}

#[tauri::command]
pub fn places(state: AppStateRef<'_>) -> Result<Vec<Place>> {
    decks::places(&*lock(&state)?)
}

/// Moves one copy of a copy row to another deck or box.
#[tauri::command]
pub fn move_copy(state: AppStateRef<'_>, copy_id: i64, to: i64) -> Result<MoveResult> {
    decks::move_copy(&mut *lock(&state)?, copy_id, to)
}

/// "Move here" / "Pull from box": one real copy of a card from a location into a deck.
#[tauri::command]
pub fn bring_here(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, from: i64) -> Result<MoveResult> {
    decks::bring_here(&mut *lock(&state)?, deck_id, &oracle_id, from)
}

/// "Mark as proxy": one proxy of the card, recorded in the deck.
#[tauri::command]
pub fn add_proxy(state: AppStateRef<'_>, deck_id: i64, oracle_id: String) -> Result<()> {
    decks::add_proxy(&mut *lock(&state)?, deck_id, &oracle_id)
}

/// Turns one copy of a row into a proxy, or back into a real card.
#[tauri::command]
pub fn set_proxy(state: AppStateRef<'_>, copy_id: i64, is_proxy: bool) -> Result<()> {
    decks::set_proxy(&mut *lock(&state)?, copy_id, is_proxy)
}

/// "Remove from deck": the list stops asking for the card; real copies still there go to `to_box`.
#[tauri::command]
pub fn remove_from_deck(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, to_box: Option<i64>) -> Result<RemoveResult> {
    decks::remove_from_deck(&mut *lock(&state)?, deck_id, &oracle_id, to_box)
}

// ---------- Stats and checks (phase 6) ----------

use crate::stats::{self, DeckStats};
use crate::tags;

/// `weight`: 0 counts every pip the same; 1 makes cheap spells' pips count most (see stats::pip_weight).
#[tauri::command]
pub fn deck_stats(state: AppStateRef<'_>, deck_id: i64, weight: f64) -> Result<DeckStats> {
    stats::deck_stats(&*lock(&state)?, deck_id, weight)
}

#[tauri::command]
pub fn set_target_bracket(state: AppStateRef<'_>, deck_id: i64, bracket: Option<i64>) -> Result<()> {
    stats::set_target_bracket(&*lock(&state)?, deck_id, bracket)
}

#[derive(Serialize)]
pub struct ListsRefresh {
    /// Lists downloaded now (empty when all were fresh).
    refreshed: Vec<String>,
}

/// Downloads the card lists the rule checks and bracket estimate use (possible commanders,
/// mass land denial, extra turns) when missing or a week old, or all of them with `force`.
#[tauri::command]
pub async fn refresh_card_lists(state: AppStateRef<'_>, force: bool) -> Result<ListsRefresh> {
    let due: Vec<&str> = if force {
        tags::SEARCHES.iter().map(|(t, _)| *t).collect()
    } else {
        tags::stale(&*lock(&state)?, tags::WEEK)?
    };
    let mut refreshed = Vec::new();
    for (tag, query) in tags::SEARCHES.iter().filter(|(t, _)| due.contains(t)) {
        let ids = state.scryfall.search_oracle_ids(query).await?;
        tags::store(&mut *lock(&state)?, tag, &ids)?;
        refreshed.push(tag.to_string());
    }
    Ok(ListsRefresh { refreshed })
}
