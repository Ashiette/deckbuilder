//! Deckbuilder: Magic: The Gathering collection and Commander deck manager.
//!
//! The Rust side owns the database, network calls and files.
//! The Svelte interface only calls the commands registered in `run()`,
//! and shows card images through the `img` URL scheme (see `images.rs`).

pub mod collection;
mod commands;
pub mod db;
pub mod decks;
pub mod error;
pub mod images;
pub mod import;
pub mod library;
pub mod resolve;
pub mod scryfall;
pub mod stats;
pub mod tags;

use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Everything the commands share, created once at start-up.
pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub scryfall: scryfall::Scryfall,
    pub images: images::ImageCache,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let state = AppState {
                db: Mutex::new(db::open(&data_dir.join("deckbuilder.sqlite"))?),
                scryfall: scryfall::Scryfall::new()?,
                images: images::ImageCache::new(data_dir.join("images")),
            };
            app.manage(Arc::new(state));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("img", |ctx, request, responder| {
            let state = ctx.app_handle().state::<Arc<AppState>>().inner().clone();
            let path = request.uri().path().to_string();
            tauri::async_runtime::spawn(async move {
                responder.respond(images::handle_request(&state, &path).await);
            });
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::lookup_cards,
            commands::library_stats,
            commands::refresh_card_data,
            commands::preview_box_import,
            commands::apply_box_import,
            commands::preview_deck_import,
            commands::apply_deck_import,
            commands::list_locations,
            commands::delete_location,
            commands::shared_cards,
            commands::resolve_shared_card,
            commands::collection_entries,
            commands::card_detail,
            commands::deck_tiles,
            commands::deck_view,
            commands::places,
            commands::move_copy,
            commands::bring_here,
            commands::add_proxy,
            commands::set_proxy,
            commands::remove_from_deck,
            commands::deck_stats,
            commands::set_target_bracket,
            commands::refresh_card_lists,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
