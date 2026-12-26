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
pub mod deckimport;
pub mod decks;
pub mod error;
pub mod french;
pub mod i18n;
pub mod images;
pub mod import;
pub mod library;
pub mod mana;
pub mod links;
pub mod palette;
pub mod pc;
pub mod pdf;
pub mod proxies;
pub mod resolve;
pub mod scryfall;
pub mod search;
pub mod stats;
pub mod sync_client;
pub mod scan;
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
    pub scan: scan::Scan,
}

/// Every command the interface can call.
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
            pc::open_link,
            pc::menu_entry,
            pc::set_menu_entry,
            pc::graphics_report,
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
            commands::read_deck_link,
            commands::preview_deck_update,
            commands::apply_deck_update,
            commands::apply_deck_import,
            commands::list_locations,
            commands::delete_location,
            commands::shared_cards,
            commands::resolve_shared_card,
            commands::collection_entries,
            commands::card_detail,
            commands::ensure_card,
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
            commands::set_proxy_in_deck,
            commands::remove_from_deck,
            commands::remove_many_from_deck,
            commands::mark_owned,
            commands::set_cards_place,
            commands::set_slots_board,
            commands::add_cards_to_deck,
            commands::one_less_in_deck,
            commands::find_cards,
            commands::add_to_box,
            commands::scan_ready,
            commands::scan_cards,
            commands::scan_photo,
            commands::scan_update,
            commands::scan_close,
            commands::add_scanned,
            commands::bought,
            commands::gather_from_boxes,
            commands::delete_decks,
            commands::deck_stats,
            commands::card_facts,
            commands::keep_trial,
            commands::set_target_bracket,
            commands::deck_themes,
            commands::set_language,
            commands::french_names,
            commands::french_refresh,
            commands::french_status,
            commands::set_deck_theme,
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

/// Linux: which graphics chip WebKitGTK draws with.
///
/// On a laptop with two chips (Intel or AMD driving the screen, plus an NVIDIA card), the graphics
/// library tries NVIDIA first: WebKitGTK draws there and hands each frame to the compositor on the
/// other chip, which fails (a blank window). Turning WebKitGTK's DMA-BUF renderer off avoided the blank
/// window but copied every frame through the processor: the whole app lagged at 2560×1600.
/// So: when the screen is on a Mesa chip (Intel, AMD), WebKitGTK is told to draw with Mesa too, and keeps
/// its fast renderer; only when NVIDIA drives every screen is the DMA-BUF renderer turned off (one plugged into
/// the NVIDIA side next to the laptop's own changes nothing: the compositor draws on the laptop's chip).
/// Nothing is changed when the user set either variable themselves.
#[cfg(target_os = "linux")]
mod linux_gpu {
    const MESA_EGL: &str = "/usr/share/glvnd/egl_vendor.d/50_mesa.json";
    const NVIDIA: &str = "0x10de";
    /// Set when the choice below was made here, so that programs started from the app do not inherit it.
    pub const CHOSEN: &str = "KHONSU_GPU";

    #[derive(Debug, PartialEq)]
    pub enum Choice {
        UseMesa,
        NoDmabuf,
        Leave,
    }

    pub fn decide(screens: &[String], mesa_available: bool) -> Choice {
        if screens.iter().any(|v| v != NVIDIA) {
            if mesa_available { Choice::UseMesa } else { Choice::Leave }
        } else if screens.is_empty() {
            Choice::Leave
        } else {
            Choice::NoDmabuf
        }
    }

    /// The PCI vendors of the chips the connected screens are plugged into ("0x8086" = Intel, "0x1002" = AMD).
    fn screen_vendors() -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some((card, _connector)) = name.split_once('-') else { continue };
            let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
            if status.trim() == "connected" {
                if let Ok(vendor) = std::fs::read_to_string(format!("/sys/class/drm/{card}/device/vendor")) {
                    found.push(vendor.trim().to_string());
                }
            }
        }
        found
    }

    /// 60 pictures a second are plenty here; a 120 or 240 Hz screen would have everything drawn two or four times
    /// as often. (WebKitGTK ignores it when the screen's rate is not a multiple of it.)
    const FPS: &str = "WEBKIT_DISPLAY_REFRESH_THROTTLE_FPS";

    pub fn choose() {
        if std::env::var_os(FPS).is_none() {
            // SAFETY: at start-up, before any other thread exists.
            unsafe { std::env::set_var(FPS, "60") };
        }
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some() || std::env::var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_some() {
            return;
        }
        let choice = decide(&screen_vendors(), std::path::Path::new(MESA_EGL).exists());
        // SAFETY: at start-up, before any other thread exists.
        unsafe {
            if choice != Choice::Leave {
                std::env::set_var(CHOSEN, "1");
            }
            match choice {
                Choice::UseMesa => std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", MESA_EGL),
                Choice::NoDmabuf => std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
                Choice::Leave => {}
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn picks_the_screens_chip() {
            let on = |v: &[&str], mesa| decide(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>(), mesa);
            assert_eq!(on(&["0x8086"], true), Choice::UseMesa); // Intel screen (Warren's laptop)
            assert_eq!(on(&["0x1002"], true), Choice::UseMesa); // AMD screen
            assert_eq!(on(&["0x10de", "0x8086"], true), Choice::UseMesa); // and another one on the NVIDIA side
            assert_eq!(on(&["0x10de"], true), Choice::NoDmabuf); // NVIDIA drives the screen
            assert_eq!(on(&["0x8086"], false), Choice::Leave); // no Mesa vendor file found
            assert_eq!(on(&[], true), Choice::Leave);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        linux_gpu::choose();
        // SAFETY: no other thread yet.
        unsafe { pc::linux::find_media_scanner() };
    }
    let builder = tauri::Builder::default();
    // First of all: a second start brings the open window forward (two apps on one database would not
    // see each other's changes).
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build());
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let conn = db::open(&data_dir.join("deckbuilder.sqlite"))?;
            // Once a sync server is set, every change is logged (the first time, everything is).
            if sync_db::state(&conn)?.url.is_some() {
                sync_db::start_tracking(&conn)?;
            }
            let state = AppState {
                db: Mutex::new(conn),
                scryfall: scryfall::Scryfall::new()?,
                images: images::ImageCache::new(data_dir.join("images")),
                scan: scan::Scan::new(data_dir.join("cards.scan")),
            };
            app.manage(Arc::new(state));
            #[cfg(target_os = "linux")]
            {
                pc::linux::refresh_menu_entry();
                if let Some(w) = app.get_webview_window("main") {
                    pc::linux::allow_camera(&w);
                }
            }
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
