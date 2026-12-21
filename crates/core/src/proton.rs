//! Works out how to start a Windows game through Proton without Steam's Play
//! button, the way Steam itself would.

use std::path::{Path, PathBuf};

use crate::game::GameDef;
use crate::steam::{self, Install, SteamError};

/// A command that runs the game, and the environment it needs.
pub struct ProtonCommand {
    pub program: PathBuf,
    pub args: Vec<PathBuf>,
    pub env: Vec<(&'static str, PathBuf)>,
}

#[derive(Debug, thiserror::Error)]
pub enum ProtonError {
    #[error(transparent)]
    Steam(#[from] SteamError),
    #[error(
        "{game} has not been started from Steam yet. Start it once from Steam so its Proton setup exists, then try again"
    )]
    NeverRun { game: String },
    #[error("cannot tell which Proton {game} uses: {path} is not in the expected form")]
    UnknownProton { game: String, path: PathBuf },
    #[error(
        "the Steam runtime this Proton needs (app {0}) is not installed; start the game once from Steam"
    )]
    NoRuntime(u32),
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub fn command(game: &GameDef, install: &Install) -> Result<ProtonCommand, ProtonError> {
    let prefix = install
        .steamapps
        .join("compatdata")
        .join(game.steam_app_id.to_string());
    // Proton records its own location here each time Steam starts the game.
    let info_file = prefix.join("config_info");
    let info = match std::fs::read_to_string(&info_file) {
        Ok(info) => info,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(ProtonError::NeverRun {
                game: game.name.clone(),
            });
        }
        Err(source) => {
            return Err(ProtonError::Read {
                path: info_file,
                source,
            });
        }
    };
    // Its second line is `<proton folder>/files/share/fonts/`.
    let proton_dir = info
        .lines()
        .nth(1)
        .and_then(|fonts| Path::new(fonts).ancestors().nth(3))
        .filter(|dir| dir.join("proton").is_file())
        .ok_or_else(|| ProtonError::UnknownProton {
            game: game.name.clone(),
            path: info_file.clone(),
        })?
        .to_owned();

    let manifest_file = proton_dir.join("toolmanifest.vdf");
    let manifest = std::fs::read_to_string(&manifest_file).map_err(|source| ProtonError::Read {
        path: manifest_file.clone(),
        source,
    })?;
    let runtime_id: u32 = steam::values(&manifest, "require_tool_appid")
        .first()
        .and_then(|id| id.parse().ok())
        .ok_or(ProtonError::UnknownProton {
            game: game.name.clone(),
            path: manifest_file,
        })?;
    let runtime = steam::find(runtime_id)?.ok_or(ProtonError::NoRuntime(runtime_id))?;

    let app_id = PathBuf::from(game.steam_app_id.to_string());
    Ok(ProtonCommand {
        program: runtime.dir.join("_v2-entry-point"),
        args: vec![
            "--verb=waitforexitandrun".into(),
            "--".into(),
            proton_dir.join("proton"),
            "waitforexitandrun".into(),
            install.dir.join(&game.executable),
        ],
        env: vec![
            (
                "STEAM_COMPAT_CLIENT_INSTALL_PATH",
                install.steam_root.clone(),
            ),
            ("STEAM_COMPAT_DATA_PATH", prefix),
            ("STEAM_COMPAT_LIBRARY_PATHS", install.steamapps.clone()),
            ("STEAM_COMPAT_INSTALL_PATH", install.dir.clone()),
            ("STEAM_COMPAT_APP_ID", app_id.clone()),
            ("SteamAppId", app_id.clone()),
            ("SteamGameId", app_id),
        ],
    })
}
