//! The desktop app: a Tauri window over `openmodkit-core`.

// Without this a release build on Windows also opens a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use openmodkit_core::{GameDef, steam};

/// A supported game and where it is installed, if it is.
#[derive(serde::Serialize)]
struct Game {
    #[serde(flatten)]
    def: GameDef,
    install_dir: Option<PathBuf>,
}

#[tauri::command]
fn games() -> Result<Vec<Game>, String> {
    openmodkit_core::bundled_games()
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|def| {
            let install_dir = steam::install_dir(def.steam_app_id).map_err(|e| e.to_string())?;
            Ok(Game { def, install_dir })
        })
        .collect()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![games])
        .run(tauri::generate_context!())
        .expect("openmodkit could not open its window");
}
