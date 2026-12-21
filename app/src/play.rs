//! Starts a game with its mods, in whichever way this system allows.

use openmodkit_core::GameDef;
use openmodkit_core::plan::Plan;
use openmodkit_core::steam::Install;
use openmodkit_core::store::Store;

/// Whether playing puts mod files into the real game folder (which then needs
/// restoring) or layers them over it.
pub const WRITES_TO_GAME_FOLDER: bool = !cfg!(target_os = "linux");

/// Sent to the interface when a game started here has closed.
#[cfg(target_os = "linux")]
const GAME_EXITED: &str = "game-exited";

#[cfg(target_os = "linux")]
pub fn start(
    app: tauri::AppHandle,
    store: &Store,
    game: &GameDef,
    install: &Install,
    plan: &Plan,
) -> Result<(), String> {
    use tauri::Emitter;

    let mut child =
        openmodkit_core::overlay::launch(store, game, install, plan).map_err(|e| e.to_string())?;
    let game_id = game.id.clone();
    std::thread::spawn(move || {
        let outcome = match child.wait() {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("lost track of the running game: {e}")),
        };
        // Nobody is left to tell if the window has gone.
        let _ = app.emit(GAME_EXITED, (game_id, outcome));
    });
    Ok(())
}

#[cfg(windows)]
pub fn start(
    _app: tauri::AppHandle,
    _store: &Store,
    game: &GameDef,
    install: &Install,
    plan: &Plan,
) -> Result<(), String> {
    openmodkit_core::links::deploy(plan, &install.dir).map_err(|e| e.to_string())?;
    // Through Steam, so the game gets its overlay, cloud saves and playtime.
    let address = format!("steam://rungameid/{}", game.steam_app_id);
    std::process::Command::new("cmd")
        .args(["/C", "start", "", &address])
        .spawn()
        .map_err(|e| format!("cannot ask Steam to start {}: {e}", game.name))?;
    Ok(())
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn start(
    _app: tauri::AppHandle,
    _store: &Store,
    game: &GameDef,
    _install: &Install,
    _plan: &Plan,
) -> Result<(), String> {
    Err(format!(
        "starting {} is not supported on this system yet",
        game.name
    ))
}
