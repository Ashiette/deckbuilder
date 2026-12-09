//! Deckbuilder: Magic: The Gathering collection and Commander deck manager.
//!
//! The Rust side owns the database, network calls and files.
//! The Svelte interface only calls the commands registered in `run()`.

use serde::Serialize;

/// Basic facts about this build, shown in the app's footer.
#[derive(Serialize)]
struct AppInfo {
    version: String,
    /// True only when the app was built with `--features sync`.
    sync_enabled: bool,
    /// "linux", "android", ...
    platform: &'static str,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        sync_enabled: cfg!(feature = "sync"),
        platform: std::env::consts::OS,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
