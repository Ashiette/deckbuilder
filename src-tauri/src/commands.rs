//! Commands the interface can call with `invoke("name", { ... })`.
//! Those that use the database are `command(async)`: they run beside the window's own thread, which would
//! otherwise stand still while they work (a plain `command` runs on it). The interface keeps their order
//! (`invoke` in `api.ts`): what changes something runs one after the other, and what reads waits for it.

use crate::i18n::{tr, trf};
use crate::db::{self, ImageSize, PrintingSummary};
use crate::error::{Error, Result};
use crate::scryfall::{identifier_from_line, Identifier};
use crate::{images, palette, AppState};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

type AppStateRef<'a> = State<'a, Arc<AppState>>;

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    /// "linux", "android", ...
    platform: &'static str,
    /// Ratadrabik's Zombie copies are offered (builds with `--features ratadrabik`).
    ratadrabik: bool,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        ratadrabik: cfg!(feature = "ratadrabik"),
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

/// Theme colours of an art crop (phase 13): computed once from the picture, then kept.
/// The art is downloaded first if it is not cached yet; unreadable art gives the default colours.
#[tauri::command]
pub async fn art_palette(state: AppStateRef<'_>, scryfall_id: String) -> Result<palette::Palette> {
    if let Some(p) = palette::stored(&*lock(&state)?, &scryfall_id)? {
        return Ok(p);
    }
    let bytes = images::get(&state, &scryfall_id, ImageSize::ArtCrop, false).await?;
    let p = tauri::async_runtime::spawn_blocking(move || palette::from_jpeg(&bytes))
        .await
        .map_err(|e| Error::Other(e.to_string()))?
        .unwrap_or(palette::DEFAULT);
    palette::store(&*lock(&state)?, &scryfall_id, p)?;
    Ok(p)
}

/// The main vivid colours of an art crop (up to three hues), for a deck's colours sheet.
#[tauri::command]
pub async fn art_colours(state: AppStateRef<'_>, scryfall_id: String) -> Result<Vec<u16>> {
    let bytes = images::get(&state, &scryfall_id, ImageSize::ArtCrop, false).await?;
    tauri::async_runtime::spawn_blocking(move || palette::jpeg_pixels(&bytes).map(palette::vivid_hues).unwrap_or_default())
        .await
        .map_err(|e| Error::Other(e.to_string()))
}

#[tauri::command(async)]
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

/// Settings › Data and storage: what the app keeps on this device.
#[derive(Serialize)]
pub struct StorageInfo {
    cards: i64,
    printings: i64,
    image_files: u64,
    image_megabytes: f64,
    /// EDHREC and Commander Spellbook answers kept (web_cache).
    web_entries: i64,
    web_megabytes: f64,
    /// When the oldest of the Scryfall lists (commanders, mass land denial, extra turns) was downloaded
    /// (seconds), none when one was never downloaded.
    lists_at: Option<i64>,
}

#[tauri::command(async)]
pub fn storage_info(state: AppStateRef<'_>) -> Result<StorageInfo> {
    let conn = lock(&state)?;
    let counts = db::counts(&conn)?;
    let (web_entries, web_bytes): (i64, i64) =
        conn.query_row("SELECT COUNT(*), COALESCE(SUM(length(body)), 0) FROM web_cache", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut lists_at: Option<i64> = None;
    for (tag, _) in tags::SEARCHES {
        let at: Option<i64> = conn
            .query_row("SELECT updated_at FROM cache_meta WHERE key = ?1", [format!("tag:{tag}")], |r| r.get(0))
            .ok();
        match at {
            None => {
                lists_at = None;
                break;
            }
            Some(t) => lists_at = Some(lists_at.map_or(t, |l: i64| l.min(t))),
        }
    }
    drop(conn);
    let (bytes, files) = state.images.usage();
    let mb = |b: f64| (b / 1_048_576.0 * 10.0).round() / 10.0;
    Ok(StorageInfo {
        cards: counts.cards as i64,
        printings: counts.printings as i64,
        image_files: files,
        image_megabytes: mb(bytes as f64),
        web_entries,
        web_megabytes: mb(web_bytes as f64),
        lists_at,
    })
}

/// Empties a cache: "images" (downloaded pictures) or "web" (EDHREC and Commander Spellbook answers).
/// Both fill again when needed; nothing of the collection is touched.
#[tauri::command(async)]
pub fn clear_cache(state: AppStateRef<'_>, what: String) -> Result<u64> {
    match what.as_str() {
        "images" => Ok(state.images.clear()),
        "web" => Ok(lock(&state)?.execute("DELETE FROM web_cache", [])? as u64),
        _ => Err(Error::Other(format!("unknown cache {what}"))),
    }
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
    /// Tokens, emblems and art cards in the file: left out of the box.
    tokens: Vec<String>,
}

/// A binder CSV read and matched: the rows to keep, and what is left out.
struct BoxFile {
    rows: Vec<import::CsvRow>,
    unknown: Vec<String>,
    errors: Vec<String>,
    tokens: Vec<String>,
}

/// Reads a binder CSV and fetches the printings the database lacks, without changing the box yet.
/// Tokens (scanned by mistake) are left out: the collection holds no tokens.
async fn read_box(state: &AppState, text: &str) -> Result<BoxFile> {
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
    let conn = lock(state)?;
    let mut rows = Vec::new();
    let mut tokens = Vec::new();
    for r in file.rows {
        if library::is_token_printing(&conn, &r.scryfall_id)? {
            tokens.push(format!("line {}: {}", r.line, r.name));
        } else {
            rows.push(r);
        }
    }
    Ok(BoxFile { rows, unknown, errors: file.errors, tokens })
}

#[tauri::command]
pub async fn preview_box_import(state: AppStateRef<'_>, name: String, text: String) -> Result<BoxPreview> {
    let name = library::clean_name(&name)?;
    let BoxFile { rows, unknown, errors, tokens } = read_box(&state, &text).await?;
    let conn = lock(&state)?;
    Ok(BoxPreview {
        exists: library::location_id(&conn, "box", &name)?.is_some(),
        total_cards: rows.iter().map(|r| r.qty).sum(),
        rows: rows.len(),
        diff: library::diff_box(&conn, &name, &rows)?,
        name,
        unknown,
        errors,
        tokens,
    })
}

#[tauri::command]
pub async fn apply_box_import(state: AppStateRef<'_>, name: String, text: String) -> Result<Vec<LocationSummary>> {
    let name = library::clean_name(&name)?;
    let rows = read_box(&state, &text).await?.rows;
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
    /// The name the list itself gives (MTG Arena's "Name …" line), to offer for a new deck.
    list_name: Option<String>,
    exists: bool,
    total_cards: i64,
    commanders: Vec<String>,
    /// Every matched line, for the crown (commander) choice and the check's pictures.
    lines: Vec<PreviewLine>,
    /// Lines no card could be matched to (they will be left out).
    unmatched: Vec<String>,
    /// The same, with their line number and text, for "Lines to check".
    not_found: Vec<NotFound>,
    errors: Vec<String>,
    /// What the missing cards would cost (Cardmarket euros, the cheapest printing when the listed one has no price).
    missing_price: f64,
}

#[derive(Serialize)]
pub struct NotFound {
    line: usize,
    /// The line as written.
    text: String,
    /// The card name read from it.
    name: String,
}

#[derive(Serialize)]
pub struct PreviewLine {
    /// Line number in the text: what `commanders` refers to.
    line: usize,
    qty: i64,
    name: String,
    oracle_id: String,
    scryfall_id: String,
    type_line: String,
    board: String,
    /// Allowed to lead a deck (Scryfall's list; true when the list is not downloaded yet).
    can_lead: bool,
    /// Real copies owned: in storage boxes, and in other decks; in the deck imported into.
    in_boxes: i64,
    in_decks: i64,
    here: i64,
    /// The box (or else deck) holding the card.
    place: Option<String>,
    price_eur: Option<f64>,
    /// The name as written, when it was corrected to this card.
    corrected_from: Option<String>,
}

/// The crown choice: the given lines become the commanders, other commander lines go to the deck.
fn crown(matched: &mut [(DeckLine, String)], commanders: &Option<Vec<usize>>) {
    if let Some(list) = commanders {
        for (l, _) in matched.iter_mut() {
            if list.contains(&l.line) {
                l.board = import::Board::Commander;
            } else if l.board == import::Board::Commander {
                l.board = import::Board::Main;
            }
        }
    }
}

async fn read_deck_full(state: &AppState, text: &str) -> Result<(Vec<(DeckLine, String)>, Vec<DeckLine>, Vec<String>)> {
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
            None => unmatched.push(l),
        }
    }
    Ok((matched, unmatched, file.errors))
}

async fn read_deck(state: &AppState, text: &str) -> Result<(Vec<(DeckLine, String)>, Vec<String>, Vec<String>)> {
    let (matched, unmatched, errors) = read_deck_full(state, text).await?;
    let unmatched = unmatched.iter().map(|l| format!("line {}: {}", l.line, l.name)).collect();
    Ok((matched, unmatched, errors))
}

/// The check of a list: every matched line with where the card is, its price and whether its name
/// was corrected; the lines not found; the commanders. `deck_id`: the deck imported into, if any.
fn build_preview(
    conn: &rusqlite::Connection,
    name: String,
    text: &str,
    matched: &[(DeckLine, String)],
    unmatched: &[DeckLine],
    errors: Vec<String>,
    deck_id: Option<i64>,
) -> Result<DeckPreview> {
    let tags = tags::Tags::load(conn)?;
    let raw: Vec<&str> = text.lines().collect();
    let mut lines = Vec::new();
    let mut missing_price = 0.0;
    for (l, id) in matched {
        let (oracle, card_name, type_line, oracle_text, price): (String, String, String, String, Option<f64>) = conn.query_row(
            "SELECT c.oracle_id, c.name, c.type_line, COALESCE(c.oracle_text, '') || ' ' || c.faces,
                    COALESCE(p.price_eur, (SELECT MIN(q.price_eur) FROM printing q WHERE q.oracle_id = c.oracle_id))
             FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let o = crate::deckimport::owned(conn, &oracle, deck_id)?;
        let missing = (l.qty - o.here - o.in_boxes - o.in_decks).max(0);
        if l.board != import::Board::Maybe && !type_line.starts_with("Basic ") {
            missing_price += missing as f64 * price.unwrap_or(0.0);
        }
        lines.push(PreviewLine {
            line: l.line,
            qty: l.qty,
            corrected_from: crate::deckimport::corrected(&l.name, &card_name),
            name: card_name,
            oracle_id: oracle.clone(),
            scryfall_id: id.clone(),
            board: l.board.as_str().to_string(),
            can_lead: !tags.known(tags::COMMANDER) || tags.can_lead(&oracle, &type_line, &oracle_text),
            type_line,
            in_boxes: o.in_boxes,
            in_decks: o.in_decks,
            here: o.here,
            place: o.place,
            price_eur: price,
        });
    }
    let commanders = lines.iter().filter(|l| l.board == "commander").map(|l| l.name.clone()).collect();
    Ok(DeckPreview {
        exists: library::location_id(conn, "deck", &name)?.is_some(),
        total_cards: matched.iter().filter(|(l, _)| l.board != import::Board::Maybe).map(|(l, _)| l.qty).sum(),
        commanders,
        lines,
        unmatched: unmatched.iter().map(|l| format!("line {}: {}", l.line, l.name)).collect(),
        not_found: unmatched
            .iter()
            .map(|l| NotFound { line: l.line, text: raw.get(l.line - 1).map(|t| t.trim().to_string()).unwrap_or_default(), name: l.name.clone() })
            .collect(),
        errors,
        missing_price: (missing_price * 100.0).round() / 100.0,
        list_name: import::parse_deck(text).name,
        name,
    })
}

#[tauri::command]
pub async fn preview_deck_import(
    state: AppStateRef<'_>,
    name: String,
    text: String,
    commanders: Option<Vec<usize>>,
) -> Result<DeckPreview> {
    let name = library::clean_name(&name)?;
    let (mut matched, unmatched, errors) = read_deck_full(&state, &text).await?;
    crown(&mut matched, &commanders);
    let conn = lock(&state)?;
    let deck = library::location_id(&conn, "deck", &name)?;
    build_preview(&conn, name, &text, &matched, &unmatched, errors, deck)
}

/// A deck read from an Archidekt, Moxfield or EDHREC link, as a list to check like a pasted one.
#[tauri::command]
pub async fn read_deck_link(state: AppStateRef<'_>, url: String) -> Result<crate::links::LinkedDeck> {
    crate::links::read_link(&state, &url).await
}

#[derive(Serialize)]
pub struct UpdatePreview {
    preview: DeckPreview,
    diff: crate::deckimport::Diff,
}

/// A new version of one of your decks' lists: the check, and what would be added and taken out.
#[tauri::command]
pub async fn preview_deck_update(state: AppStateRef<'_>, deck_id: i64, text: String, commanders: Option<Vec<usize>>) -> Result<UpdatePreview> {
    let (mut matched, unmatched, errors) = read_deck_full(&state, &text).await?;
    crown(&mut matched, &commanders);
    let conn = lock(&state)?;
    let name = place_name(&conn, deck_id);
    let diff = crate::deckimport::diff(&conn, deck_id, &matched)?;
    Ok(UpdatePreview { preview: build_preview(&conn, name, &text, &matched, &unmatched, errors, Some(deck_id))?, diff })
}

/// Replaces a deck's list with the new version; the real copies of cards taken out go to the box
/// chosen for each, or stay in the deck. One undoable step.
#[tauri::command]
pub async fn apply_deck_update(
    state: AppStateRef<'_>,
    deck_id: i64,
    text: String,
    commanders: Option<Vec<usize>>,
    removed: Vec<crate::deckimport::Removed>,
    wish_missing: Option<bool>,
) -> Result<()> {
    let (mut matched, _, _) = read_deck(&state, &text).await?;
    crown(&mut matched, &commanders);
    let ids: Vec<String> = matched.iter().map(|(_, id)| id.clone()).collect();
    {
        let mut conn = lock(&state)?;
        let label = trf("{name} updated", &[("name", &place_name(&conn, deck_id))]);
        crate::undo::step(&mut conn, &label, |c| {
            crate::deckimport::apply_update(c, deck_id, &matched, &removed)?;
            if wish_missing.unwrap_or(false) {
                crate::wishlist::add_missing(c, deck_id)?;
            }
            Ok(())
        })?;
    }
    prefetch_later(&state, ids);
    Ok(())
}

/// True when the two printings' cards can lead a deck together.
#[tauri::command(async)]
pub fn can_pair(state: AppStateRef<'_>, a: String, b: String) -> Result<bool> {
    crate::stats::can_pair(&*lock(&state)?, &a, &b)
}

#[tauri::command]
pub async fn apply_deck_import(
    state: AppStateRef<'_>,
    name: String,
    text: String,
    commanders: Option<Vec<usize>>,
    physical: Option<bool>,
    wish_missing: Option<bool>,
) -> Result<Vec<LocationSummary>> {
    let name = library::clean_name(&name)?;
    let (mut matched, _, _) = read_deck(&state, &text).await?;
    crown(&mut matched, &commanders);
    let physical = physical.unwrap_or(true);
    let ids: Vec<String> = matched.iter().map(|(_, id)| id.clone()).collect();
    let list = {
        let mut conn = lock(&state)?;
        let id = library::replace_deck_with(&mut conn, &name, &matched, physical)?;
        // The missing cards on the wishlist, for this deck.
        if wish_missing.unwrap_or(false) {
            crate::wishlist::add_missing(&conn, id)?;
        }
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

#[tauri::command(async)]
pub fn list_locations(state: AppStateRef<'_>) -> Result<Vec<LocationSummary>> {
    library::list_locations(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn delete_location(state: AppStateRef<'_>, id: i64) -> Result<Vec<LocationSummary>> {
    let mut conn = lock(&state)?;
    let label = format!("{} deleted", place_name(&conn, id));
    crate::undo::step(&mut conn, &label, |c| library::delete_location(c, id))?;
    library::list_locations(&conn)
}

#[tauri::command(async)]
pub fn shared_cards(state: AppStateRef<'_>) -> Result<Vec<SharedCard>> {
    library::shared_cards(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn resolve_shared_card(state: AppStateRef<'_>, oracle_id: String, decisions: Vec<DeckDecision>) -> Result<()> {
    undoable(&state, tr("Shared card sorted out").into(), |c| library::resolve_shared(c, &oracle_id, &decisions))
}

// ---------- Collection (phase 4) ----------

use crate::collection::{self, CardDetail, CollectionEntry};

#[tauri::command(async)]
pub fn collection_entries(state: AppStateRef<'_>, include_decks: bool) -> Result<Vec<CollectionEntry>> {
    collection::collection(&*lock(&state)?, include_decks)
}

#[tauri::command(async)]
pub fn card_detail(state: AppStateRef<'_>, oracle_id: String) -> Result<CardDetail> {
    collection::card_detail(&*lock(&state)?, &oracle_id)
}

/// Fetches a card that isn't stored yet (an opponent's commander), so its details can be shown.
#[tauri::command]
pub async fn ensure_card(state: AppStateRef<'_>, oracle_id: String, scryfall_id: Option<String>) -> Result<()> {
    collection::ensure_card(&state, &oracle_id, scryfall_id.as_deref()).await
}

// ---------- Decks (phase 5) ----------

use crate::decks::{self, DeckTile, DeckView, MoveResult, Place, RemoveResult};

#[tauri::command(async)]
pub fn deck_list(state: AppStateRef<'_>) -> Result<Vec<crate::home::HomeDeck>> {
    crate::home::deck_list(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn deck_tiles(state: AppStateRef<'_>) -> Result<Vec<DeckTile>> {
    decks::deck_tiles(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn deck_view(state: AppStateRef<'_>, deck_id: i64) -> Result<DeckView> {
    decks::deck_view(&*lock(&state)?, deck_id)
}

#[tauri::command(async)]
pub fn places(state: AppStateRef<'_>) -> Result<Vec<Place>> {
    decks::places(&*lock(&state)?)
}

/// Moves one copy of a copy row to another deck or box.
/// Scryfall's rulings for a card (kept 30 days).
/// French card names known on this device: [oracle id, English name, French name].
#[tauri::command(async)]
pub fn french_names(state: AppStateRef<'_>) -> Result<Vec<(String, String, String)>> {
    crate::french::names(&*lock(&state)?)
}

/// Asks Scryfall for the French of up to 60 cards not known yet (in French only), stored 20 at a
/// time. How many cards are still to ask afterwards: the interface calls again until none are
/// left, showing the new names after each call, so a failure halfway loses nothing.
#[tauri::command]
pub async fn french_refresh(state: AppStateRef<'_>) -> Result<usize> {
    if !crate::i18n::french() {
        return Ok(0);
    }
    let ids = crate::french::missing(&*lock(&state)?, crate::db::now())?;
    let now_ids: Vec<String> = ids.iter().take(60).cloned().collect();
    for chunk in now_ids.chunks(20) {
        let list = crate::french::fetch(&state.scryfall, chunk).await?;
        crate::french::store(&*lock(&state)?, &list, crate::db::now())?;
    }
    Ok(ids.len() - now_ids.len())
}

/// Settings › Data: how far the French card names are.
#[tauri::command(async)]
pub fn french_status(state: AppStateRef<'_>) -> Result<crate::french::Status> {
    crate::french::status(&*lock(&state)?)
}

#[tauri::command]
pub async fn card_rulings(state: AppStateRef<'_>, oracle_id: String) -> Result<Vec<crate::web::Ruling>> {
    crate::web::rulings(&state, &oracle_id).await
}

#[tauri::command(async)]
pub fn move_copy(state: AppStateRef<'_>, copy_id: i64, to: i64) -> Result<MoveResult> {
    let label = trf("Moved to {name}", &[("name", &place_name(&*lock(&state)?, to))]);
    undoable(&state, label, |c| decks::move_copy(c, copy_id, to))
}

/// "Move here" / "Pull from box": one real copy of a card from a location into a deck.
#[tauri::command(async)]
pub fn bring_here(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, from: i64) -> Result<MoveResult> {
    let label = trf("Moved to {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::bring_here(c, deck_id, &oracle_id, from))
}

/// "Mark as proxy": one proxy of the card, recorded in the deck.
#[tauri::command(async)]
pub fn add_proxy(state: AppStateRef<'_>, deck_id: i64, oracle_id: String) -> Result<()> {
    undoable(&state, tr("Proxy added").into(), |c| decks::add_proxy(c, deck_id, &oracle_id))
}

/// The deck's card sheet: one copy of the card in the deck becomes a proxy, or back a real card.
#[tauri::command(async)]
pub fn set_proxy_in_deck(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, is_proxy: bool) -> Result<()> {
    let label = if is_proxy { tr("Marked as proxy") } else { tr("Marked as real") };
    undoable(&state, label.into(), |c| decks::set_proxy_in_deck(c, deck_id, &oracle_id, is_proxy))
}

/// Turns one copy of a row into a proxy, or back into a real card.
#[tauri::command(async)]
pub fn set_proxy(state: AppStateRef<'_>, copy_id: i64, is_proxy: bool) -> Result<()> {
    let label = if is_proxy { tr("Marked as proxy") } else { tr("Marked as real") };
    undoable(&state, label.into(), |c| decks::set_proxy(c, copy_id, is_proxy))
}

/// "Remove from deck": the list stops asking for the card; real copies still there go to `to_box`.
#[tauri::command(async)]
pub fn remove_from_deck(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, to_box: Option<i64>) -> Result<RemoveResult> {
    let label = trf("Removed from {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::remove_from_deck(c, deck_id, &oracle_id, to_box))
}

/// "Remove from deck" for several cards at once (one undo step).
#[tauri::command(async)]
pub fn remove_many_from_deck(state: AppStateRef<'_>, deck_id: i64, oracle_ids: Vec<String>, to_box: Option<i64>) -> Result<RemoveResult> {
    let label = trf("{n} cards removed from {name}", &[("n", &oracle_ids.len()), ("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| {
        let mut total = RemoveResult { moved: 0, discarded: 0 };
        for o in &oracle_ids {
            let r = decks::remove_from_deck(c, deck_id, o, to_box)?;
            total.moved += r.moved;
            total.discarded += r.discarded;
        }
        Ok(total)
    })
}

/// The chosen cards of a deck become real copies in it (see `decks::mark_owned`).
#[tauri::command(async)]
pub fn mark_owned(state: AppStateRef<'_>, deck_id: i64, oracle_ids: Vec<String>) -> Result<decks::OwnedResult> {
    let label = trf("Marked as owned in {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::mark_owned(c, deck_id, &oracle_ids, false))
}

/// The chosen cards of a deck: here (from the boxes), a proxy, or in a box (see `decks::set_place`).
#[tauri::command(async)]
pub fn set_cards_place(
    state: AppStateRef<'_>,
    deck_id: i64,
    oracle_ids: Vec<String>,
    place: decks::PlaceTo,
    to_box: Option<i64>,
) -> Result<decks::PlaceResult> {
    let label = trf("Cards moved in {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::set_place(c, deck_id, &oracle_ids, place, to_box))
}

/// Several cards of a deck to the maybeboard ("maybe") or the main deck ("main").
#[tauri::command(async)]
pub fn set_slots_board(state: AppStateRef<'_>, deck_id: i64, slot_ids: Vec<i64>, board: String) -> Result<()> {
    let label = if board == "maybe" { tr("Moved to the maybeboard") } else { tr("Moved to the main deck") };
    undoable(&state, label.into(), |c| decks::set_boards(c, deck_id, &slot_ids, &board))
}

/// "+ Add card": cards added to the main deck (qty each); those in `here` get real copies in it.
#[tauri::command(async)]
pub fn add_cards_to_deck(state: AppStateRef<'_>, deck_id: i64, items: Vec<(String, i64)>, here: Vec<String>) -> Result<decks::OwnedResult> {
    let n: i64 = items.iter().map(|(_, q)| q).sum();
    let place = place_name(&*lock(&state)?, deck_id);
    let label = if n == 1 { trf("Added to {name}", &[("name", &place)]) } else { trf("{n} cards added to {name}", &[("n", &n), ("name", &place)]) };
    undoable(&state, label, |c| decks::add_cards(c, deck_id, &items, &here))
}

/// "+ Add cards" in the Collection: the cards found, from the database or (online) Scryfall.
#[tauri::command]
pub async fn find_cards(state: AppStateRef<'_>, query: String, online: bool) -> Result<Vec<crate::advice::Suggestion>> {
    crate::advice::find_cards(&state, &query, online).await
}

/// "+ Add cards" in the Collection: (printing, copies, foil) recorded in a box (or a new one).
/// Returns the box's id and the copies added.
#[tauri::command(async)]
pub fn add_to_box(state: AppStateRef<'_>, box_id: Option<i64>, new_box: Option<String>, items: Vec<(String, i64, bool)>) -> Result<(i64, i64)> {
    let n: i64 = items.iter().map(|(_, q, _)| q).sum();
    let label = if n == 1 { tr("Card added to the collection").to_string() } else { trf("{n} cards added to the collection", &[("n", &n)]) };
    undoable(&state, label, |c| crate::library::add_to_box(c, box_id, new_box.as_deref(), &items))
}

// ---------- Scanning cards with the camera (scan.rs) ----------

use crate::scan;

/// Loads the scanner (the screen opened); says how many printings it knows and from which day.
#[tauri::command]
pub async fn scan_ready(state: AppStateRef<'_>) -> Result<scan::Ready> {
    state.scan.ready().await
}

/// Every card in a camera picture (JPEG, base64). `known`: the cards already counted, only located.
#[tauri::command]
pub async fn scan_cards(state: AppStateRef<'_>, jpeg: String, known: Vec<String>) -> Result<Vec<scan::Card>> {
    state.scan.cards(jpeg, Some(known)).await
}

/// Every card in a photo taken before.
#[tauri::command]
pub async fn scan_photo(state: AppStateRef<'_>, jpeg: String) -> Result<Vec<scan::Card>> {
    state.scan.cards(jpeg, None).await
}

/// Learns the cards released since the scanner's list was made. Returns the printings added.
#[tauri::command]
pub async fn scan_update(state: AppStateRef<'_>) -> Result<usize> {
    scan::update(&state).await
}

/// The screen closed: frees the memory.
#[tauri::command(async)]
pub fn scan_close(state: AppStateRef<'_>) {
    state.scan.close();
}

/// Records scanned cards in a box (or a new one), fetching from Scryfall the printings not known yet.
/// Returns the box's id and the copies added.
#[tauri::command]
pub async fn add_scanned(state: AppStateRef<'_>, box_id: Option<i64>, new_box: Option<String>, items: Vec<crate::library::NewCopy>) -> Result<(i64, i64)> {
    let wants: Vec<crate::resolve::Want> = items.iter().map(|i| crate::resolve::Want::Id(i.scryfall_id.clone())).collect();
    if crate::resolve::resolve(&state, &wants).await?.iter().any(Option::is_none) {
        return Err(Error::Other(tr("Scryfall does not know one of these cards: choose its printing again").into()));
    }
    let n: i64 = items.iter().map(|i| i.qty).sum();
    let label = if n == 1 { tr("Card added to the collection").to_string() } else { trf("{n} cards added to the collection", &[("n", &n)]) };
    undoable(&state, label, |c| crate::library::add_copies(c, box_id, new_box.as_deref(), &items))
}

/// The − button on a deck's card (see `decks::one_less`).
#[tauri::command(async)]
pub fn one_less_in_deck(state: AppStateRef<'_>, deck_id: i64, slot_id: i64, to_box: Option<i64>) -> Result<RemoveResult> {
    let label = trf("One fewer in {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::one_less(c, deck_id, slot_id, to_box))
}

/// Deletes several decks; their real cards go to `to_box`, or are deleted too when None.
#[tauri::command(async)]
pub fn delete_decks(state: AppStateRef<'_>, ids: Vec<i64>, to_box: Option<i64>) -> Result<i64> {
    let label = if ids.len() == 1 { trf("{name} deleted", &[("name", &place_name(&*lock(&state)?, ids[0]))]) } else { trf("{n} decks deleted", &[("n", &ids.len())]) };
    undoable(&state, label, |c| decks::delete_decks(c, &ids, to_box))
}

// ---------- Stats and checks (phase 6) ----------

use crate::stats::{self, DeckStats};
use crate::tags;

/// `weight`: 0 counts every pip the same; 1 makes cheap spells' pips count most (see stats::pip_weight).
#[tauri::command(async)]
pub fn deck_stats(state: AppStateRef<'_>, deck_id: i64, weight: f64) -> Result<DeckStats> {
    stats::deck_stats(&*lock(&state)?, deck_id, weight)
}

/// What Recon calculates with, for cards in the deck or not.
#[tauri::command(async)]
pub fn card_facts(state: AppStateRef<'_>, deck_id: i64, oracles: Vec<String>) -> Result<Vec<stats::CardFacts>> {
    stats::card_facts(&*lock(&state)?, deck_id, &oracles)
}

/// Recon's Keep: the cards tried out and in become the deck's list.
#[tauri::command(async)]
pub fn keep_trial(state: AppStateRef<'_>, deck_id: i64, outs: Vec<(String, i64)>, ins: Vec<(String, i64)>, to_box: Option<i64>) -> Result<()> {
    let label = trf("Changes kept in {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::keep_trial(c, deck_id, &outs, &ins, to_box))
}

#[tauri::command(async)]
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
        // The commander search also keeps each commander's name, colours and art (phase 13).
        let ids = if *tag == tags::COMMANDER {
            let list = state.scryfall.search_commanders(query).await?;
            crate::games::store_commander_options(&mut *lock(&state)?, &list)?;
            list.into_iter().map(|c| c.oracle_id).collect()
        } else {
            state.scryfall.search_oracle_ids(query).await?
        };
        tags::store(&mut *lock(&state)?, tag, &ids)?;
        refreshed.push(tag.to_string());
    }
    Ok(ListsRefresh { refreshed })
}

// ---------- Backup and decklists (phase 7, every build) ----------

use crate::sync_db;

/// Writes a file where the person chose in the save dialog: a path on the PC, a content://
/// address on Android (any folder, Downloads included).
fn write_chosen(app: &tauri::AppHandle, path: &str, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    use std::str::FromStr;
    use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};
    let target = FilePath::from_str(path).map_err(|_| Error::Other("bad file path".into()))?;
    let mut opts = OpenOptions::new();
    opts.read(false).write(true).create(true).truncate(true);
    let mut f = app.fs().open(target, opts)?;
    f.write_all(bytes)?;
    f.sync_all().ok();
    Ok(())
}

/// Saves text (a backup or a decklist) where the person chose.
#[tauri::command]
pub fn save_text(app: tauri::AppHandle, path: String, text: String) -> Result<()> {
    write_chosen(&app, &path, text.as_bytes())
}

/// Every box, deck, copy, slot and proxy list entry, as one JSON text.
#[tauri::command(async)]
pub fn backup_json(state: AppStateRef<'_>) -> Result<String> {
    Ok(serde_json::to_string(&sync_db::backup(&*lock(&state)?)?)?)
}

#[derive(Serialize)]
pub struct Restored {
    records: usize,
    skipped: Vec<String>,
}

/// Replaces all boxes and decks with a backup's content.
#[tauri::command]
pub async fn import_backup(state: AppStateRef<'_>, text: String) -> Result<Restored> {
    let b = sync_db::read_backup(&text)?;
    let (printings, cards) = sync_db::missing_scryfall(&*lock(&state)?, &b.records)?;
    if !printings.is_empty() || !cards.is_empty() {
        let ids: Vec<Identifier> = printings
            .iter()
            .map(|id| Identifier::Id { id: id.clone() })
            .chain(cards.iter().map(|o| Identifier::Oracle { oracle_id: o.clone() }))
            .collect();
        let lookup = state.scryfall.collection(&ids).await?;
        db::store_cards(&mut *lock(&state)?, &lookup.cards)?;
        prefetch_later(&state, lookup.cards.iter().map(|(c, _)| c.id.clone()).collect());
    }
    let report = sync_db::restore(&mut *lock(&state)?, &b.records)?;
    Ok(Restored { records: report.applied, skipped: report.skipped })
}

#[derive(Serialize)]
pub struct DeckText {
    name: String,
    text: String,
}

/// A deck as a TXT decklist (the format the importer reads).
#[tauri::command(async)]
pub fn deck_txt(state: AppStateRef<'_>, deck_id: i64) -> Result<DeckText> {
    let (name, text) = sync_db::deck_txt(&*lock(&state)?, deck_id)?;
    Ok(DeckText { name, text })
}

// ---------- Proxy list and token maker (phase 8) ----------

use crate::proxies::{self, Entry, Sheet};

#[tauri::command(async)]
pub fn proxy_list(state: AppStateRef<'_>) -> Result<Vec<Entry>> {
    proxies::list(&*lock(&state)?)
}

/// `kind`: card, zombie_copy or copy_token (tokens: `add_token_to_proxies`).
#[tauri::command(async)]
pub fn add_to_proxies(state: AppStateRef<'_>, kind: String, scryfall_id: String, qty: i64, deck_id: Option<i64>, lang: String) -> Result<()> {
    proxies::add(&*lock(&state)?, &kind, &scryfall_id, qty, deck_id, &lang)
}

/// An official token: its data is fetched from Scryfall the first time.
#[tauri::command]
pub async fn add_token_to_proxies(state: AppStateRef<'_>, scryfall_id: String, qty: i64, deck_id: Option<i64>) -> Result<()> {
    proxies::ensure_printing(&state, &scryfall_id).await?;
    proxies::add(&*lock(&state)?, "token", &scryfall_id, qty, deck_id, "en")?;
    prefetch_later(&state, vec![scryfall_id]);
    Ok(())
}

#[tauri::command(async)]
pub fn update_proxy(state: AppStateRef<'_>, id: i64, qty: Option<i64>, selected: Option<bool>, lang: Option<String>) -> Result<()> {
    proxies::update(&*lock(&state)?, id, qty, selected, lang.as_deref())
}

#[tauri::command(async)]
pub fn remove_proxies(state: AppStateRef<'_>, ids: Vec<i64>) -> Result<()> {
    undoable(&state, tr("Removed from the proxy list").into(), |c| proxies::remove(c, &ids))
}

#[tauri::command(async)]
pub fn select_all_proxies(state: AppStateRef<'_>, selected: bool) -> Result<()> {
    proxies::select_all(&*lock(&state)?, selected)
}

#[tauri::command(async)]
pub fn add_missing_to_proxies(state: AppStateRef<'_>, deck_id: i64, lang: String) -> Result<i64> {
    undoable(&state, tr("Added to the proxy list").into(), |c| proxies::add_missing(c, deck_id, &lang))
}

// ---------- Wishlist, notes, whole-deck pull (phase 9) ----------

#[tauri::command(async)]
pub fn wishlist(state: AppStateRef<'_>) -> Result<Vec<crate::wishlist::WishEntry>> {
    crate::wishlist::list(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn add_to_wishlist(
    state: AppStateRef<'_>,
    oracle_id: String,
    qty: i64,
    deck_id: Option<i64>,
    scryfall_id: Option<String>,
) -> Result<()> {
    crate::wishlist::add(&*lock(&state)?, &oracle_id, qty, deck_id, scryfall_id.as_deref())
}

#[derive(Serialize)]
pub struct PrintingChoice {
    pub scryfall_id: String,
    pub set_code: String,
    pub set_name: String,
    pub collector_number: String,
    pub price_eur: Option<f64>,
    pub owned: i64,
}

/// Every paper printing of a card, to pin one (fetched from Scryfall and stored; the printings
/// already known are given when Scryfall cannot be reached).
#[tauri::command]
pub async fn card_printings(state: AppStateRef<'_>, oracle_id: String) -> Result<Vec<PrintingChoice>> {
    let fetched = state.scryfall.prints_of(&oracle_id).await;
    let mut conn = lock(&state)?;
    let order: Vec<String> = match &fetched {
        Ok(cards) => {
            db::store_cards(&mut conn, cards)?;
            cards.iter().map(|(c, _)| c.id.clone()).collect()
        }
        Err(_) => Vec::new(),
    };
    let mut st = conn.prepare(
        "SELECT p.scryfall_id, p.set_code, p.set_name, p.collector_number, p.price_eur,
                (SELECT COALESCE(SUM(qty), 0) FROM copy WHERE scryfall_id = p.scryfall_id AND NOT is_proxy)
         FROM printing p WHERE p.oracle_id = ?1
         ORDER BY json_extract(p.raw, '$.released_at') DESC, p.set_code, p.collector_number",
    )?;
    let mut list = st
        .query_map([&oracle_id], |r| {
            Ok(PrintingChoice {
                scryfall_id: r.get(0)?,
                set_code: r.get(1)?,
                set_name: r.get(2)?,
                collector_number: r.get(3)?,
                price_eur: r.get(4)?,
                owned: r.get(5)?,
            })
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // Scryfall's paper printings only, when it answered (other languages found locally stay out).
    if !order.is_empty() {
        list.retain(|p| order.contains(&p.scryfall_id) || p.owned > 0);
    } else if let Err(e) = fetched {
        if list.is_empty() {
            return Err(e);
        }
    }
    Ok(list)
}

#[tauri::command(async)]
pub fn update_wish(state: AppStateRef<'_>, id: i64, qty: i64, scryfall_id: Option<String>) -> Result<()> {
    crate::wishlist::update(&*lock(&state)?, id, qty, scryfall_id.as_deref())
}

#[tauri::command(async)]
pub fn remove_wishes(state: AppStateRef<'_>, ids: Vec<i64>) -> Result<()> {
    undoable(&state, tr("Removed from the wishlist").into(), |c| crate::wishlist::remove(c, &ids))
}

/// "I bought it" (wishlist, shopping list): `qty` real copies of the printing arrive in `to` (a deck
/// or a box) and the wishlist asks for that many fewer (`wish_id` first). One undoable step.
#[tauri::command(async)]
pub fn bought(state: AppStateRef<'_>, scryfall_id: String, qty: i64, foil: bool, to: i64, wish_id: Option<i64>) -> Result<decks::MoveResult> {
    use rusqlite::OptionalExtension;
    let label = trf("Bought, in {name}", &[("name", &place_name(&*lock(&state)?, to))]);
    undoable(&state, label, |c| {
        let r = decks::receive(c, to, &scryfall_id, qty, foil)?;
        let oracle: String = c.query_row("SELECT oracle_id FROM printing WHERE scryfall_id = ?1", [&scryfall_id], |r| r.get(0))?;
        let deck: Option<i64> = c.query_row("SELECT id FROM location WHERE id = ?1 AND kind = 'deck'", [to], |r| r.get(0)).optional()?;
        crate::wishlist::bought(c, &oracle, qty, wish_id, deck)?;
        Ok(r)
    })
}

#[tauri::command(async)]
pub fn add_missing_to_wishlist(state: AppStateRef<'_>, deck_id: i64) -> Result<i64> {
    undoable(&state, tr("Added to the wishlist").into(), |c| crate::wishlist::add_missing(c, deck_id))
}

#[tauri::command(async)]
pub fn set_wish_buy_first(state: AppStateRef<'_>, ids: Vec<i64>, on: bool) -> Result<()> {
    crate::wishlist::set_buy_first(&*lock(&state)?, &ids, on)
}

#[tauri::command(async)]
pub fn set_wish_deck(state: AppStateRef<'_>, id: i64, deck_id: Option<i64>) -> Result<()> {
    crate::wishlist::set_deck(&*lock(&state)?, id, deck_id)
}

#[tauri::command(async)]
pub fn wishlist_text(state: AppStateRef<'_>, ids: Option<Vec<i64>>) -> Result<String> {
    crate::wishlist::export_text(&*lock(&state)?, ids.as_deref())
}

#[tauri::command(async)]
pub fn pull_from_boxes(state: AppStateRef<'_>, deck_id: i64) -> Result<decks::PullResult> {
    let label = trf("Pulled into {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::pull_from_boxes(c, deck_id))
}

/// "Gather from boxes": the cards ticked, (card, box, copies), come into the deck. One undoable step.
#[tauri::command(async)]
pub fn gather_from_boxes(state: AppStateRef<'_>, deck_id: i64, items: Vec<(String, i64, i64)>) -> Result<decks::PullResult> {
    let label = trf("Gathered into {name}", &[("name", &place_name(&*lock(&state)?, deck_id))]);
    undoable(&state, label, |c| decks::gather(c, deck_id, &items))
}

/// The deck ready for the playmat. Token data missing from the database is fetched from
/// Scryfall in one go, so their pictures can be shown.
#[tauri::command]
pub async fn play_deck(state: AppStateRef<'_>, deck_id: i64) -> Result<decks::PlayDeck> {
    let deck = decks::play_deck(&*lock(&state)?, deck_id)?;
    let missing: Vec<crate::scryfall::Identifier> = {
        let conn = lock(&state)?;
        let mut v = Vec::new();
        for (id, _, _) in &deck.tokens {
            if !library::has_printing(&conn, id)? {
                v.push(crate::scryfall::Identifier::Id { id: id.clone() });
            }
        }
        v
    };
    if !missing.is_empty()
        && let Ok(lookup) = state.scryfall.collection(&missing).await
    {
        crate::db::store_cards(&mut *lock(&state)?, &lookup.cards)?;
    }
    Ok(deck)
}

// ---------- Deck-building help: EDHREC and Commander Spellbook (phase 11) ----------

/// EDHREC's suggestions for the deck's commanders, matched against the collection.
#[tauri::command]
pub async fn deck_suggestions(state: AppStateRef<'_>, deck_id: i64) -> Result<crate::advice::Suggestions> {
    let (commanders, _) = crate::advice::combo_lists(&*lock(&state)?, deck_id)?;
    if commanders.is_empty() {
        return Err(Error::Other(tr("this deck has no commander: set one to get EDHREC's suggestions").into()));
    }
    let aim = crate::stats::deck_aim(&*lock(&state)?, deck_id)?;
    let mut first_error = None;
    for filter in aim_fallbacks(&aim) {
        match crate::advice::suggestions(&state, &commanders, Some(deck_id), &filter).await {
            Ok(s) => return Ok(s),
            Err(e) => {
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.expect("at least one page tried"))
}

/// The EDHREC pages to try for a deck's aim, the closest first: bracket and theme, theme alone,
/// bracket alone, the commander's whole page (EDHREC lacks a page for some pairs).
fn aim_fallbacks(aim: &crate::web::EdhrecFilter) -> Vec<crate::web::EdhrecFilter> {
    use crate::web::EdhrecFilter;
    let mut v: Vec<EdhrecFilter> = Vec::new();
    for f in [
        aim.clone(),
        EdhrecFilter { bracket: None, ..aim.clone() },
        EdhrecFilter { theme: None, ..aim.clone() },
        EdhrecFilter::default(),
    ] {
        if !v.contains(&f) {
            v.push(f);
        }
    }
    v
}

/// Info › the kind of deck: the commander's EDHREC themes (for the bracket aimed for when EDHREC has
/// that page), most played first, and the theme chosen.
#[derive(Serialize)]
pub struct DeckThemes {
    pub themes: Vec<crate::web::Theme>,
    pub theme: Option<String>,
}

#[tauri::command]
pub async fn deck_themes(state: AppStateRef<'_>, deck_id: i64) -> Result<DeckThemes> {
    let (commanders, _) = crate::advice::combo_lists(&*lock(&state)?, deck_id)?;
    let aim = crate::stats::deck_aim(&*lock(&state)?, deck_id)?;
    if commanders.is_empty() {
        return Ok(DeckThemes { themes: Vec::new(), theme: aim.theme });
    }
    let by_bracket = crate::web::EdhrecFilter { theme: None, budget: None, bracket: aim.bracket };
    let page = match crate::web::edhrec_page(&state, &commanders, &by_bracket).await {
        Ok(p) if !p.themes.is_empty() => p,
        _ => crate::web::edhrec_page(&state, &commanders, &Default::default()).await?,
    };
    Ok(DeckThemes { themes: page.themes, theme: aim.theme })
}

/// The interface's language, for the messages written here: its texts, by their English.
#[tauri::command]
pub fn set_language(lang: String, texts: std::collections::HashMap<String, String>) {
    crate::i18n::set(&lang, texts);
}

#[tauri::command(async)]
pub fn set_deck_theme(state: AppStateRef<'_>, deck_id: i64, theme: Option<String>) -> Result<()> {
    crate::stats::set_deck_theme(&*lock(&state)?, deck_id, theme.as_deref())
}

/// Combos in the deck and combos one card away (Commander Spellbook).
#[tauri::command]
pub async fn deck_combos(state: AppStateRef<'_>, deck_id: i64) -> Result<crate::advice::DeckCombos> {
    crate::advice::deck_combos(&state, deck_id).await
}

// ---------- Build tab (phase 12) ----------

#[tauri::command(async)]
pub fn commander_candidates(state: AppStateRef<'_>) -> Result<Vec<crate::advice::Candidate>> {
    crate::advice::commander_candidates(&*lock(&state)?)
}

/// Every card that can lead a deck together with this commander (Build › + Partner), owned or not:
/// a Scryfall search (Partner, Partner with, Friends forever, Backgrounds, Doctor's companion),
/// the cards stored, then checked one by one. Owned ones first, then the most played on EDHREC.
/// Without the network: the owned ones only.
#[tauri::command]
pub async fn partner_options(state: AppStateRef<'_>, oracle_id: String) -> Result<Vec<crate::advice::Candidate>> {
    let query = crate::stats::partner_search(&*lock(&state)?, &oracle_id)?;
    let Some(query) = query else { return Ok(Vec::new()) };
    let mut order: Vec<String> = Vec::new();
    match state.scryfall.search(&query).await {
        Ok(found) => {
            order = found.cards.iter().filter_map(|(c, _)| c.oracle_id()).collect();
            db::store_cards(&mut *lock(&state)?, &found.cards)?;
        }
        Err(_) => {}
    }
    let conn = lock(&state)?;
    for c in crate::advice::commander_candidates(&conn)? {
        if !order.contains(&c.oracle_id) {
            order.push(c.oracle_id);
        }
    }
    let mut out = Vec::new();
    for o in order {
        if o == oracle_id || !crate::stats::can_pair_cards(&conn, &oracle_id, &o).unwrap_or(false) {
            continue;
        }
        if let Some(c) = crate::advice::commander_candidate(&conn, &o)? {
            out.push(c);
        }
    }
    // Owned first (stable: EDHREC order kept within each part).
    out.sort_by_key(|c| c.added_at == 0);
    Ok(out)
}

/// A commander from the list of every commander (Build › All commanders): its card is fetched from
/// Scryfall and stored the first time, so EDHREC, its text and the new deck work as for an owned one.
#[tauri::command]
pub async fn online_commander(state: AppStateRef<'_>, oracle_id: String, scryfall_id: String) -> Result<crate::advice::Candidate> {
    let known = crate::advice::commander_candidate(&*lock(&state)?, &oracle_id)?;
    if let Some(c) = known {
        return Ok(c);
    }
    let lookup = state.scryfall.collection(&[Identifier::Id { id: scryfall_id }]).await?;
    db::store_cards(&mut *lock(&state)?, &lookup.cards)?;
    crate::advice::commander_candidate(&*lock(&state)?, &oracle_id)?
        .ok_or_else(|| Error::Other(tr("Scryfall doesn't know this card").into()))
}

/// EDHREC's suggestions for one or two commanders (by oracle ID), not tied to a deck.
#[tauri::command]
pub async fn build_suggestions(
    state: AppStateRef<'_>,
    commanders: Vec<String>,
    filter: Option<crate::web::EdhrecFilter>,
) -> Result<crate::advice::Suggestions> {
    let names = commander_names(&state, &commanders)?;
    crate::advice::suggestions(&state, &names, None, &filter.unwrap_or_default()).await
}

fn commander_names(state: &AppStateRef<'_>, oracles: &[String]) -> Result<Vec<String>> {
    let conn = lock(state)?;
    let mut v = Vec::new();
    for o in oracles {
        v.push(conn.query_row("SELECT name FROM card WHERE oracle_id = ?1", [o], |r| r.get::<_, String>(0))?);
    }
    Ok(v)
}

/// EDHREC's average deck for commanders (by oracle ID) and a theme / bracket / budget, checked
/// against the collection (Build › + Decklist).
#[tauri::command]
pub async fn average_decklist(
    state: AppStateRef<'_>,
    commanders: Vec<String>,
    filter: Option<crate::web::EdhrecFilter>,
) -> Result<crate::advice::Decklist> {
    let names = commander_names(&state, &commanders)?;
    let entries = crate::web::average_deck(&state, &names, &filter.unwrap_or_default()).await?;
    crate::advice::decklist(&state, &entries).await
}

/// A pasted or opened decklist (ManaBox, Moxfield, Archidekt text) checked against the collection;
/// sideboard and maybeboard lines are left out.
#[tauri::command]
pub async fn check_decklist(state: AppStateRef<'_>, text: String) -> Result<crate::advice::Decklist> {
    let file = crate::import::parse_deck(&text);
    let entries: Vec<(String, i64)> = file
        .lines
        .into_iter()
        .filter(|l| l.board != crate::import::Board::Maybe)
        .map(|l| (l.name, l.qty))
        .collect();
    crate::advice::decklist(&state, &entries).await
}

/// What the Build tab shows of a commander before starting: EDHREC's deck count, its themes, and how
/// much of its average deck the collection holds (cards this device has never seen count as not owned).
#[derive(Serialize)]
pub struct CommanderPreview {
    pub num_decks: i64,
    pub themes: Vec<crate::web::Theme>,
    pub average_owned: i64,
    pub average_total: i64,
}

#[tauri::command]
pub async fn commander_preview(state: AppStateRef<'_>, commanders: Vec<String>) -> Result<CommanderPreview> {
    let names = commander_names(&state, &commanders)?;
    let page = crate::web::edhrec_page(&state, &names, &Default::default()).await?;
    let avg = crate::web::average_deck(&state, &names, &Default::default()).await.unwrap_or_default();
    let conn = lock(&state)?;
    let mut owned = 0;
    let mut total = 0;
    for (n, q) in &avg {
        total += q;
        let has: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM card c JOIN printing p ON p.oracle_id = c.oracle_id JOIN copy cp ON cp.scryfall_id = p.scryfall_id
             WHERE (c.name = ?1 OR c.name LIKE ?1 || ' // %') AND NOT cp.is_proxy) OR ?1 IN ('Plains','Island','Swamp','Mountain','Forest','Wastes')",
            [n],
            |r| r.get(0),
        )?;
        if has {
            owned += q;
        }
    }
    Ok(CommanderPreview { num_decks: page.num_decks, themes: page.themes.into_iter().take(5).collect(), average_owned: owned, average_total: total })
}

/// Cards matching a search that fit a colour identity (the Build tab's search).
#[tauri::command]
pub async fn search_cards(state: AppStateRef<'_>, query: String, identity: String) -> Result<Vec<crate::advice::Suggestion>> {
    crate::advice::search_cards(&state, &query, &identity).await
}

#[tauri::command(async)]
pub fn owned_in_identity(state: AppStateRef<'_>, identity: String) -> Result<Vec<crate::advice::Suggestion>> {
    crate::advice::owned_in_identity(&*lock(&state)?, &identity)
}

#[tauri::command]
pub async fn create_planned_deck(
    state: AppStateRef<'_>,
    name: String,
    commanders: Vec<String>,
    cards: Vec<String>,
    basics: Vec<(String, i64)>,
) -> Result<i64> {
    crate::advice::create_deck(&state, &name, &commanders, &cards, &basics).await
}

// ---------- Adding a list or a file to an existing deck ----------

#[derive(Serialize)]
pub struct AddLine {
    pub name: String,
    pub scryfall_id: String,
    pub oracle_id: String,
    pub qty: i64,
    /// "main" or "maybe" (commander lines go to the deck: the commander stays as it is).
    pub board: String,
    /// Copies of this card the deck's list already wants.
    pub in_deck: i64,
    pub in_boxes: i64,
    pub in_other_decks: i64,
}

#[derive(Serialize)]
pub struct AddPreview {
    pub lines: Vec<AddLine>,
    /// Cards the deck does not have yet (what "Add" would add).
    pub new_cards: i64,
    pub unmatched: Vec<String>,
    pub errors: Vec<String>,
}

/// A TXT decklist (ManaBox, EDHREC, Moxfield…) or a ManaBox CSV, as (printing, qty, board).
async fn read_any_list(state: &AppState, text: &str) -> Result<(Vec<(String, i64, String)>, Vec<String>, Vec<String>)> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_lowercase();
    if first.contains("scryfall id") {
        let BoxFile { rows, unknown, errors, .. } = read_box(state, text).await?;
        let known: Vec<(String, i64, String)> = {
            let conn = lock(state)?;
            rows.into_iter()
                .filter(|r| {
                    conn.query_row("SELECT 1 FROM printing WHERE scryfall_id = ?1", [&r.scryfall_id], |_| Ok(()))
                        .is_ok()
                })
                .map(|r| (r.scryfall_id, r.qty, "main".to_string()))
                .collect()
        };
        Ok((known, unknown, errors))
    } else {
        let (matched, unmatched, errors) = read_deck(state, text).await?;
        let items = matched
            .into_iter()
            .map(|(l, id)| (id, l.qty, if l.board == import::Board::Maybe { "maybe" } else { "main" }.to_string()))
            .collect();
        Ok((items, unmatched, errors))
    }
}

/// The list's cards, one line per card and board, with what the deck and the collection already have.
fn add_lines(conn: &rusqlite::Connection, deck_id: i64, items: &[(String, i64, String)]) -> Result<Vec<AddLine>> {
    let mut out: Vec<AddLine> = Vec::new();
    for (sid, qty, board) in items {
        let (oracle, name): (String, String) = conn.query_row(
            "SELECT c.oracle_id, c.name FROM printing p JOIN card c ON c.oracle_id = p.oracle_id WHERE p.scryfall_id = ?1",
            [sid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if let Some(l) = out.iter_mut().find(|l| l.oracle_id == oracle && &l.board == board) {
            l.qty += qty;
            continue;
        }
        let in_deck: i64 = conn.query_row(
            "SELECT COALESCE(SUM(qty), 0) FROM deck_slot WHERE deck_id = ?1 AND oracle_id = ?2 AND board != 'maybe'",
            rusqlite::params![deck_id, oracle],
            |r| r.get(0),
        )?;
        let (in_boxes, in_other_decks): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(CASE WHEN l.kind = 'box' THEN cp.qty END), 0),
                    COALESCE(SUM(CASE WHEN l.kind = 'deck' AND l.id != ?2 THEN cp.qty END), 0)
             FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id JOIN location l ON l.id = cp.location_id
             WHERE p.oracle_id = ?1 AND NOT cp.is_proxy",
            rusqlite::params![oracle, deck_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        out.push(AddLine {
            name,
            scryfall_id: sid.clone(),
            oracle_id: oracle,
            qty: *qty,
            board: board.clone(),
            in_deck,
            in_boxes,
            in_other_decks,
        });
    }
    Ok(out)
}

/// What adding this list (pasted, or a TXT/CSV file) to the deck would do.
#[tauri::command]
pub async fn preview_add_to_deck(state: AppStateRef<'_>, deck_id: i64, text: String) -> Result<AddPreview> {
    let (items, unmatched, errors) = read_any_list(&state, &text).await?;
    let conn = lock(&state)?;
    let lines = add_lines(&conn, deck_id, &items)?;
    let new_cards = lines.iter().filter(|l| l.board == "main").map(|l| (l.qty - l.in_deck).max(0)).sum();
    Ok(AddPreview { lines, new_cards, unmatched, errors })
}

/// Adds the list to the deck's list (cards already in the deck are not doubled; nothing moves).
#[tauri::command]
pub async fn apply_add_to_deck(state: AppStateRef<'_>, deck_id: i64, text: String) -> Result<i64> {
    let (items, _, _) = read_any_list(&state, &text).await?;
    let mut conn = lock(&state)?;
    let lines = add_lines(&conn, deck_id, &items)?;
    let merged: Vec<(String, i64, String)> = lines.into_iter().map(|l| (l.oracle_id, l.qty, l.board)).collect();
    let label = trf("Cards added to {name}", &[("name", &place_name(&conn, deck_id))]);
    crate::undo::step(&mut conn, &label, |c| decks::merge_into_list(c, deck_id, &merged))
}

/// Adds a card to a deck's list (board: main or maybe) without moving copies.
#[tauri::command(async)]
pub fn add_to_deck_list(state: AppStateRef<'_>, deck_id: i64, oracle_id: String, board: String) -> Result<()> {
    if !matches!(board.as_str(), "main" | "maybe") {
        return Err(Error::Other("unknown board".into()));
    }
    decks::add_to_list(&*lock(&state)?, deck_id, &oracle_id, &board)
}

#[tauri::command(async)]
pub fn deck_notes(state: AppStateRef<'_>, deck_id: i64) -> Result<String> {
    decks::deck_notes(&*lock(&state)?, deck_id)
}

#[tauri::command(async)]
pub fn set_deck_notes(state: AppStateRef<'_>, deck_id: i64, notes: String) -> Result<()> {
    decks::set_deck_notes(&*lock(&state)?, deck_id, &notes)
}

#[tauri::command(async)]
pub fn is_ratadrabik_deck(state: AppStateRef<'_>, deck_id: i64) -> Result<bool> {
    if !cfg!(feature = "ratadrabik") {
        return Ok(false);
    }
    proxies::is_ratadrabik_deck(&*lock(&state)?, deck_id)
}

#[tauri::command(async)]
pub fn add_zombie_copies(state: AppStateRef<'_>, deck_id: i64) -> Result<i64> {
    if !cfg!(feature = "ratadrabik") {
        return Err(Error::Other("Zombie copies are not part of this build".into()));
    }
    undoable(&state, tr("Zombie copies added").into(), |c| proxies::add_zombie_copies(c, deck_id))
}

/// The data the interface draws a copy token from.
#[tauri::command(async)]
pub fn token_card(state: AppStateRef<'_>, kind: String, scryfall_id: String) -> Result<proxies::TokenCard> {
    proxies::token_card(&*lock(&state)?, &scryfall_id, kind == "zombie_copy")
}

/// Keeps the copy token picture the interface drew (PNG, base64).
#[tauri::command(async)]
pub fn save_token_image(state: AppStateRef<'_>, kind: String, scryfall_id: String, png_base64: String) -> Result<()> {
    use base64::Engine;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(png_base64.trim())
        .map_err(|e| Error::Other(format!("token picture: {e}")))?;
    if !proxies::valid_token_key(&kind, &scryfall_id) || !bytes.starts_with(b"\x89PNG") {
        return Err(Error::Other("not a token picture".into()));
    }
    let path = state.images.token_path(&kind, &scryfall_id);
    std::fs::create_dir_all(path.parent().expect("has a folder"))?;
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

/// The PDF made by `prepare_proxies`, waiting for the person to choose where it goes.
static PENDING_PDF: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

/// Makes the PDF of the ticked entries (kept in memory). Done before asking where to save,
/// so that a problem shows up as a message rather than an empty file.
#[tauri::command]
pub async fn prepare_proxies(state: AppStateRef<'_>) -> Result<Sheet> {
    let (bytes, sheet) = proxies::sheet(&state).await?;
    *PENDING_PDF.lock().map_err(|_| Error::Other("lock poisoned".into()))? = Some(bytes);
    Ok(sheet)
}

/// Writes the prepared PDF where the person chose.
#[tauri::command]
pub fn save_prepared_proxies(app: tauri::AppHandle, path: String) -> Result<()> {
    let bytes = PENDING_PDF
        .lock()
        .map_err(|_| Error::Other("lock poisoned".into()))?
        .take()
        .ok_or_else(|| Error::Other(tr("the PDF is not ready: print again").into()))?;
    write_chosen(&app, &path, &bytes)
}

// ---------- Sync with a self-hosted server (phase 7) ----------

mod sync_commands {
    use super::*;
    use crate::sync_client::{self, FirstSync, SyncOutcome};
    use deckbuilder_sync::Status;

    #[tauri::command(async)]
    pub fn sync_settings(state: AppStateRef<'_>) -> Result<sync_db::SyncState> {
        sync_db::state(&*lock(&state)?)
    }

    /// `token`: None (or empty) keeps the saved one.
    #[tauri::command(async)]
    pub fn set_sync_settings(state: AppStateRef<'_>, url: String, token: Option<String>, device_name: String) -> Result<sync_db::SyncState> {
        let conn = lock(&state)?;
        sync_db::set_settings(&conn, &url, token.as_deref().filter(|t| !t.trim().is_empty()), &device_name)?;
        let st = sync_db::state(&conn)?;
        // From the first server on, changes are logged to be sent.
        if st.url.is_some() {
            sync_db::start_tracking(&conn)?;
            return sync_db::state(&conn);
        }
        Ok(st)
    }

    #[tauri::command]
    pub async fn check_sync_server(state: AppStateRef<'_>) -> Result<Status> {
        sync_client::check(&state).await
    }

    #[tauri::command]
    pub async fn sync_now(state: AppStateRef<'_>, first: Option<FirstSync>) -> Result<SyncOutcome> {
        let (outcome, new_printings) = sync_client::sync_now(&state, first).await?;
        prefetch_later(&state, new_printings);
        Ok(outcome)
    }

    #[tauri::command(async)]
    pub fn sync_conflicts(state: AppStateRef<'_>) -> Result<Vec<sync_db::Conflict>> {
        sync_db::conflicts(&*lock(&state)?)
    }

    #[tauri::command(async)]
    pub fn mark_sync_conflicts_seen(state: AppStateRef<'_>) -> Result<()> {
        sync_db::mark_conflicts_seen(&*lock(&state)?)
    }
}
pub use sync_commands::*;

// ---------- Phase 13: profiles, game log, game in progress, commanders, deck accent ----------

use crate::games;

#[tauri::command(async)]
pub fn profiles(state: AppStateRef<'_>) -> Result<Vec<games::Profile>> {
    games::profiles(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn save_profile(state: AppStateRef<'_>, id: Option<i64>, name: String, is_me: bool) -> Result<i64> {
    games::save_profile(&*lock(&state)?, id, &name, is_me)
}

#[tauri::command(async)]
pub fn delete_profile(state: AppStateRef<'_>, id: i64) -> Result<()> {
    undoable(&state, tr("Profile deleted").into(), |c| games::delete_profile(c, id))
}

#[tauri::command(async)]
pub fn games(state: AppStateRef<'_>) -> Result<Vec<games::Game>> {
    games::games(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn save_game(state: AppStateRef<'_>, game: games::GameInput) -> Result<i64> {
    games::save_game(&*lock(&state)?, &game)
}

#[tauri::command(async)]
pub fn delete_game(state: AppStateRef<'_>, id: i64) -> Result<()> {
    undoable(&state, tr("Game deleted").into(), |c| games::delete_game(c, id))
}

#[tauri::command(async)]
pub fn game_defaults(state: AppStateRef<'_>) -> Result<games::GameDefaults> {
    games::game_defaults(&*lock(&state)?)
}

/// (deck id, games logged), most played first.
#[tauri::command(async)]
pub fn most_played_decks(state: AppStateRef<'_>) -> Result<Vec<(i64, i64)>> {
    games::most_played(&*lock(&state)?)
}

#[derive(Serialize)]
pub struct LiveGame {
    state: String,
    updated_at: i64,
}

#[tauri::command(async)]
pub fn live_game(state: AppStateRef<'_>) -> Result<Option<LiveGame>> {
    Ok(games::live_game(&*lock(&state)?)?.map(|(state, updated_at)| LiveGame { state, updated_at }))
}

#[tauri::command(async)]
pub fn save_live_game(state: AppStateRef<'_>, game: String) -> Result<()> {
    games::save_live_game(&*lock(&state)?, &game)
}

#[tauri::command(async)]
pub fn clear_live_game(state: AppStateRef<'_>) -> Result<()> {
    games::clear_live_game(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn find_commanders(state: AppStateRef<'_>, query: String) -> Result<Vec<games::CommanderOption>> {
    games::find_commanders(&*lock(&state)?, &query, 30)
}

#[tauri::command(async)]
pub fn set_slot_board(state: AppStateRef<'_>, deck_id: i64, slot_id: i64, board: String, partner: bool) -> Result<()> {
    let label = match board.as_str() {
        "commander" => tr("Commander changed"),
        "maybe" => tr("Moved to the maybeboard"),
        _ => tr("Moved to the main deck"),
    };
    undoable(&state, label.into(), |c| decks::set_slot_board(c, deck_id, slot_id, &board, partner))
}

#[tauri::command(async)]
pub fn set_slot_printing(state: AppStateRef<'_>, deck_id: i64, slot_id: i64, scryfall_id: Option<String>) -> Result<()> {
    undoable(&state, tr("Printing changed").into(), |c| decks::set_slot_printing(c, deck_id, slot_id, scryfall_id.as_deref()))
}

#[tauri::command(async)]
pub fn set_deck_accent(state: AppStateRef<'_>, deck_id: i64, hue: Option<i64>) -> Result<()> {
    decks::set_accent(&*lock(&state)?, deck_id, hue)
}

#[tauri::command(async)]
pub fn home(state: AppStateRef<'_>) -> Result<crate::home::Home> {
    crate::home::home(&*lock(&state)?)
}

// ---------- Undo ----------

/// Runs an action as one undoable step (see undo.rs).
fn undoable<T>(state: &AppStateRef<'_>, label: String, f: impl FnOnce(&mut rusqlite::Connection) -> Result<T>) -> Result<T> {
    crate::undo::step(&mut *lock(state)?, &label, f)
}

/// A box's or deck's name, for an undo label.
/// A label with one name in it, in the language chosen ("Moved to {}" / "Déplacée vers {}").
fn place_name(conn: &rusqlite::Connection, id: i64) -> String {
    conn.query_row("SELECT name FROM location WHERE id = ?1", [id], |r| r.get(0)).unwrap_or_else(|_| "?".into())
}

/// What chosen decks need that the collection lacks (Lists › Shopping list).
#[tauri::command(async)]
pub fn shopping_list(state: AppStateRef<'_>, decks: Vec<i64>, one_each: bool) -> Result<crate::wishlist::ShoppingList> {
    crate::wishlist::shopping_list(&*lock(&state)?, &decks, one_each)
}

#[tauri::command(async)]
/// `skip`: cards left out of the shopping list on this device (swiped away), not added.
pub fn shopping_to_wishlist(state: AppStateRef<'_>, decks: Vec<i64>, one_each: bool, skip: Vec<String>) -> Result<i64> {
    undoable(&state, tr("Added to the wishlist").into(), |c| crate::wishlist::shopping_to_wishlist(c, &decks, one_each, &skip))
}

/// Refreshes the wishlist's prices from Scryfall and records today's (once a day unless `force`).
/// Returns the printings refreshed (0 when already done today).
#[tauri::command]
pub async fn refresh_wish_prices(state: AppStateRef<'_>, force: bool) -> Result<usize> {
    let today = crate::wishlist::today();
    let ids = {
        let conn = lock(&state)?;
        let last: Option<i64> = conn
            .query_row("SELECT updated_at FROM cache_meta WHERE key = 'wish_prices'", [], |r| r.get(0))
            .ok();
        if !force && last.is_some_and(|t| t / 86_400 == today) {
            return Ok(0);
        }
        crate::wishlist::wished_printings(&conn)?
    };
    let wanted: Vec<Identifier> = ids.iter().map(|id| Identifier::Id { id: id.clone() }).collect();
    let lookup = state.scryfall.collection(&wanted).await?;
    let mut conn = lock(&state)?;
    db::store_cards(&mut conn, &lookup.cards)?;
    crate::wishlist::record_prices(&conn, today)?;
    conn.execute(
        "INSERT INTO cache_meta (key, updated_at) VALUES ('wish_prices', ?1)
         ON CONFLICT(key) DO UPDATE SET updated_at = excluded.updated_at",
        [db::now()],
    )?;
    Ok(ids.len())
}

/// Owned copies and cheapest price of each card (the Build tab's picks).
#[tauri::command(async)]
pub fn card_market(state: AppStateRef<'_>, oracle_ids: Vec<String>) -> Result<Vec<crate::advice::Market>> {
    crate::advice::market(&*lock(&state)?, &oracle_ids)
}

/// Search everywhere: cards, decks, boxes, opponents.
#[tauri::command(async)]
pub fn search_all(state: AppStateRef<'_>, query: String) -> Result<crate::search::SearchResults> {
    crate::search::search(&*lock(&state)?, &query)
}

/// Saves an opponent's usual commanders (oracle ids; two for partners).
#[tauri::command(async)]
pub fn set_profile_commanders(state: AppStateRef<'_>, id: i64, commanders: Vec<Vec<String>>, hidden: Vec<Vec<String>>) -> Result<()> {
    undoable(&state, tr("Opponent's commanders changed").into(), |c| games::set_profile_commanders(c, id, &commanders, &hidden))
}

/// A swap: `out` leaves the deck (its real copy goes to the box `in` comes from) and one real copy
/// of `in` comes in from a box. One undoable step.
#[tauri::command(async)]
pub fn swap_cards(state: AppStateRef<'_>, deck_id: i64, out_oracle: String, in_oracle: String) -> Result<()> {
    let (box_id, label) = {
        let conn = lock(&state)?;
        let box_id: i64 = conn
            .query_row(
                "SELECT cp.location_id FROM copy cp JOIN printing p ON p.scryfall_id = cp.scryfall_id
                 JOIN location l ON l.id = cp.location_id
                 WHERE p.oracle_id = ?1 AND l.kind = 'box' AND NOT cp.is_proxy ORDER BY cp.id LIMIT 1",
                [&in_oracle],
                |r| r.get(0),
            )
            .map_err(|_| Error::Other(tr("no copy of that card is in a box any more").into()))?;
        let name = |o: &str| conn.query_row("SELECT name FROM card WHERE oracle_id = ?1", [o], |r| r.get::<_, String>(0));
        (box_id, trf("{old} swapped for {new}", &[("old", &name(&out_oracle)?), ("new", &name(&in_oracle)?)]))
    };
    undoable(&state, label, |c| {
        decks::remove_from_deck(c, deck_id, &out_oracle, Some(box_id))?;
        decks::bring_here(c, deck_id, &in_oracle, box_id)?;
        Ok(())
    })
}

/// The last action, if it can still be undone (shown as "… · Undo").
#[tauri::command(async)]
pub fn undo_offer(state: AppStateRef<'_>) -> Result<Option<crate::undo::Offer>> {
    crate::undo::offer(&*lock(&state)?)
}

#[tauri::command(async)]
pub fn undo(state: AppStateRef<'_>, id: i64) -> Result<String> {
    crate::undo::undo(&mut *lock(&state)?, id)
}
