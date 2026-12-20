//! The desktop app: a Tauri window over `openmodkit-core`.

// Without this a release build on Windows also opens a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use openmodkit_core::GameDef;

#[tauri::command]
fn games() -> Result<Vec<GameDef>, String> {
    openmodkit_core::bundled_games().map_err(|e| e.to_string())
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![games])
        .run(tauri::generate_context!())
        .expect("openmodkit could not open its window");
}
