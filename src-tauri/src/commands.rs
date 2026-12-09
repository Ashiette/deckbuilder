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
