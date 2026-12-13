//! Khonsu : MTG Commander Deckbuilder (internally "deckbuilder"): Magic: The Gathering collection and Commander deck manager.
//!
//! The Rust side owns the database, network calls and files.
//! The Svelte interface only calls the commands registered in `run()`,
//! and shows card images through the `img` URL scheme (see `images.rs`).

pub mod advice;
pub mod collection;
mod commands;
pub mod db;
pub mod games;
pub mod home;
pub mod decks;
pub mod error;
pub mod images;
pub mod import;
pub mod library;
pub mod palette;
pub mod pdf;
pub mod proxies;
pub mod resolve;
pub mod scryfall;
pub mod search;
pub mod stats;
#[cfg(feature = "sync")]
pub mod sync_client;
pub mod sync_db;
pub mod tags;
pub mod undo;
pub mod web;
pub mod wishlist;

use std::sync::{Arc, Mutex};
use tauri::Manager;

/// Everything the commands share, created once at start-up.
pub struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub scryfall: scryfall::Scryfall,
    pub images: images::ImageCache,
}

/// Every command the interface can call; sync builds add the sync commands.
#[cfg(not(feature = "sync"))]
macro_rules! handlers {
    () => {
        all_handlers!()
    };
}
#[cfg(feature = "sync")]
macro_rules! handlers {
    () => {
        all_handlers!(
            commands::sync_settings,
            commands::set_sync_settings,
            commands::check_sync_server,
            commands::sync_now,
            commands::sync_conflicts,
            commands::mark_sync_conflicts_seen
        )
    };
}
macro_rules! all_handlers {
    ($($extra:path),*) => {
        tauri::generate_handler![
            commands::app_info,
            commands::lookup_cards,
            commands::library_stats,
            commands::storage_info,
            commands::clear_cache,
            commands::art_palette,
            commands::home,
            commands::profiles,
            commands::save_profile,
            commands::delete_profile,
            commands::games,
            commands::save_game,
            commands::delete_game,
            commands::game_defaults,
            commands::most_played_decks,
            commands::live_game,
            commands::save_live_game,
            commands::clear_live_game,
            commands::find_commanders,
            commands::set_deck_accent,
            commands::set_wish_buy_first,
            commands::set_wish_deck,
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
            commands::deck_list,
            commands::art_colours,
            commands::set_slot_board,
            commands::set_slot_printing,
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
            commands::save_text,
            commands::backup_json,
            commands::import_backup,
            commands::deck_txt,
            commands::proxy_list,
            commands::add_to_proxies,
            commands::add_token_to_proxies,
            commands::update_proxy,
            commands::remove_proxies,
            commands::select_all_proxies,
            commands::add_missing_to_proxies,
            commands::is_ratadrabik_deck,
            commands::wishlist,
            commands::add_to_wishlist,
            commands::update_wish,
            commands::remove_wishes,
            commands::add_missing_to_wishlist,
            commands::wishlist_text,
            commands::pull_from_boxes,
            commands::deck_notes,
            commands::play_deck,
            commands::deck_suggestions,
            commands::deck_combos,
            commands::add_to_deck_list,
            commands::card_printings,
            commands::preview_add_to_deck,
            commands::apply_add_to_deck,
            commands::commander_candidates,
            commands::online_commander,
            commands::partner_options,
            commands::build_suggestions,
            commands::average_decklist,
            commands::check_decklist,
            commands::commander_preview,
            commands::owned_in_identity,
            commands::search_cards,
            commands::card_rulings,
            commands::undo_offer,
            commands::swap_cards,
            commands::shopping_list,
            commands::search_all,
            commands::card_market,
            commands::set_profile_commanders,
            commands::refresh_wish_prices,
            commands::shopping_to_wishlist,
            commands::undo,
            commands::create_planned_deck,
            commands::set_deck_notes,
            commands::add_zombie_copies,
            commands::prepare_proxies,
            commands::can_pair,
            commands::save_prepared_proxies,
            commands::token_card,
            commands::save_token_image,
            $($extra),*
        ]
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Linux: WebKitGTK's DMA-BUF renderer shows a blank window on some Wayland set-ups (Hyprland with
    // some graphics drivers, among others). Turned off unless the user set the variable themselves.
    #[cfg(target_os = "linux")]
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        // SAFETY: at start-up, before any other thread exists.
        unsafe { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1") };
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let conn = db::open(&data_dir.join("deckbuilder.sqlite"))?;
            // Sync builds log every change from now on (the first time, everything is logged).
            #[cfg(feature = "sync")]
            sync_db::start_tracking(&conn)?;
            let state = AppState {
                db: Mutex::new(conn),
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
        .invoke_handler(handlers!())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
