//! The desktop app: a Tauri window over `openmodkit-core`.

// Without this a release build on Windows also opens a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod play;

use std::path::PathBuf;

use openmodkit_core::plan::{self, Conflict};
use openmodkit_core::steam::{self, Install};
use openmodkit_core::store::{Mod, Store};
use openmodkit_core::{GameDef, links};

/// A supported game and where it is installed, if it is.
#[derive(serde::Serialize)]
struct Game {
    #[serde(flatten)]
    def: GameDef,
    install_dir: Option<PathBuf>,
    art: steam::Art,
}

type CommandResult<T> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Looks a game up by the id the interface sent, so that ids are only ever
/// ones this build knows.
fn game(id: &str) -> CommandResult<GameDef> {
    openmodkit_core::bundled_games()
        .map_err(text)?
        .into_iter()
        .find(|game| game.id == id)
        .ok_or_else(|| format!("`{id}` is not a supported game"))
}

fn installed(game: &GameDef) -> CommandResult<Install> {
    steam::find(game.steam_app_id)
        .map_err(text)?
        .ok_or_else(|| format!("{} is not installed in any Steam library", game.name))
}

/// Runs slow work off the interface's thread.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> CommandResult<T> + Send + 'static,
) -> CommandResult<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
}

#[tauri::command]
fn games() -> CommandResult<Vec<Game>> {
    openmodkit_core::bundled_games()
        .map_err(text)?
        .into_iter()
        .map(|def| {
            let install_dir = steam::find(def.steam_app_id).map_err(text)?.map(|i| i.dir);
            let art = steam::art(def.steam_app_id);
            Ok(Game {
                def,
                install_dir,
                art,
            })
        })
        .collect()
}

#[tauri::command]
fn mods(game_id: &str) -> CommandResult<Vec<Mod>> {
    Store::open()
        .map_err(text)?
        .mods(&game(game_id)?.id)
        .map_err(text)
}

#[tauri::command]
async fn install_mod(game_id: String, archive: PathBuf) -> CommandResult<Mod> {
    background(move || {
        let game = game(&game_id)?;
        let install_dir = steam::find(game.steam_app_id).map_err(text)?.map(|i| i.dir);
        Store::open()
            .map_err(text)?
            .install(&game, install_dir.as_deref(), &archive)
            .map_err(text)
    })
    .await
}

#[tauri::command]
fn set_order(game_id: &str, order: Vec<(String, bool)>) -> CommandResult<()> {
    Store::open()
        .map_err(text)?
        .set_order(&game(game_id)?.id, &order)
        .map_err(text)
}

#[tauri::command]
async fn remove_mod(game_id: String, mod_id: String) -> CommandResult<()> {
    background(move || {
        Store::open()
            .map_err(text)?
            .remove(&game(&game_id)?.id, &mod_id)
            .map_err(text)
    })
    .await
}

/// The files that several switched-on mods change differently. Slow the first
/// time mods share an archive, because the archive is merged to find out.
#[tauri::command]
async fn conflicts(game_id: String) -> CommandResult<Vec<Conflict>> {
    background(move || {
        let game = game(&game_id)?;
        let install = installed(&game)?;
        let store = Store::open().map_err(text)?;
        Ok(plan::plan(&store, &game, &install.dir)
            .map_err(text)?
            .conflicts)
    })
    .await
}

#[tauri::command]
async fn play(app: tauri::AppHandle, game_id: String) -> CommandResult<()> {
    background(move || {
        let game = game(&game_id)?;
        let install = installed(&game)?;
        let store = Store::open().map_err(text)?;
        let plan = plan::plan(&store, &game, &install.dir).map_err(text)?;
        play::start(app, &store, &game, &install, &plan)
    })
    .await
}

/// Takes every mod file back out of the game folder. Only does anything where
/// `play::writes_to_game_folder`.
#[tauri::command]
async fn restore(game_id: String) -> CommandResult<()> {
    background(move || links::purge(&installed(&game(&game_id)?)?.dir).map_err(text)).await
}

#[tauri::command]
fn writes_to_game_folder() -> bool {
    play::writes_to_game_folder()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            games,
            mods,
            install_mod,
            set_order,
            remove_mod,
            conflicts,
            play,
            restore,
            writes_to_game_folder
        ])
        .run(tauri::generate_context!())
        .expect("openmodkit could not open its window");
}
