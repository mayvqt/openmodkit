use include_dir::{Dir, include_dir};
use serde::{Deserialize, Serialize};

static GAMES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../games");

/// The engine handler a game's mods are built with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Mtframework,
}

/// One supported game, as described by a file in `games/`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GameDef {
    pub id: String,
    pub name: String,
    pub engine: Engine,
    pub steam_app_id: u32,
    /// The program that starts the game, relative to the game folder.
    pub executable: String,
    /// Names found directly in the game folder, used to line a mod's files
    /// up with it.
    pub root_markers: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum GameDefError {
    #[error("games/{file} is not valid UTF-8")]
    NotUtf8 { file: String },
    #[error("games/{file}: {source}")]
    Parse {
        file: String,
        source: toml::de::Error,
    },
    #[error("games/{file}: id `{id}` must match the file name")]
    IdMismatch { file: String, id: String },
}

/// Every game definition compiled into the binary, sorted by name.
pub fn bundled_games() -> Result<Vec<GameDef>, GameDefError> {
    let mut games = Vec::new();
    for entry in GAMES.files() {
        let file = entry.path().display().to_string();
        let text = entry
            .contents_utf8()
            .ok_or_else(|| GameDefError::NotUtf8 { file: file.clone() })?;
        let game: GameDef = toml::from_str(text).map_err(|source| GameDefError::Parse {
            file: file.clone(),
            source,
        })?;
        // The file name is the id, so two files can never claim the same game.
        if entry.path().file_stem().and_then(|s| s.to_str()) != Some(game.id.as_str()) {
            return Err(GameDefError::IdMismatch { file, id: game.id });
        }
        games.push(game);
    }
    games.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(games)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_games_load() {
        let games = bundled_games().expect("every file in games/ must be a valid definition");
        assert!(games.iter().any(|g| g.id == "re1-hd"));
        assert!(games.iter().any(|g| g.id == "re0-hd"));
    }
}
