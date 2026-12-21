//! The mod store: every installed mod, kept outside the game folder.
//!
//! Layout under the store's root:
//! `games/<game id>/mods/<mod id>/mod.toml` describes a mod, and `files/`
//! beside it holds the mod's files laid out as the game folder expects.
//! `games/<game id>/profile.toml` lists the mods in priority order and says
//! which are switched on.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archive::{self, ArchiveError};
use crate::game::GameDef;
use crate::layout::{self, LayoutError};

/// Where a mod came from, kept so it can later be checked for updates.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    /// An archive the user downloaded themselves.
    Local { file_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Mod {
    /// The mod's folder name in the store.
    #[serde(skip_deserializing)]
    pub id: String,
    pub name: String,
    pub source: Source,
    /// Whether the mod is switched on; kept in the profile, not with the mod.
    #[serde(skip_deserializing)]
    pub enabled: bool,
}

/// What `mod.toml` holds: a mod without the parts kept elsewhere.
#[derive(Serialize)]
struct ModFile<'a> {
    name: &'a str,
    source: &'a Source,
}

#[derive(Debug, Default, Deserialize, Serialize)]
struct Profile {
    #[serde(default)]
    mods: Vec<ProfileEntry>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ProfileEntry {
    id: String,
    enabled: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[cfg(not(windows))]
    #[error("this system has no user data folder to keep mods in")]
    NoDataDir,
    #[cfg(windows)]
    #[error("cannot tell which folder the program is in, to keep mods beside it: {0}")]
    NoProgramDir(std::io::Error),
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(transparent)]
    Archive(#[from] ArchiveError),
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error("{path} is damaged: {source}")]
    BadFile {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("there is no installed mod called `{0}`")]
    NoSuchMod(String),
}

fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> StoreError {
    let path = path.to_owned();
    move |source| StoreError::Io {
        action,
        path,
        source,
    }
}

pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The store this system uses. On Windows it is a `mods` folder beside
    /// the program, so the app and its mods move together as one folder;
    /// elsewhere programs live in system folders, and it is the user's data
    /// folder.
    pub fn open() -> Result<Self, StoreError> {
        #[cfg(windows)]
        {
            let program = std::env::current_exe().map_err(StoreError::NoProgramDir)?;
            let beside = program.parent().expect("a program file is in a folder");
            Ok(Self::at(beside.join("mods")))
        }
        #[cfg(not(windows))]
        {
            let data = dirs::data_dir().ok_or(StoreError::NoDataDir)?;
            Ok(Self::at(data.join("openmodkit")))
        }
    }

    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    fn game_dir(&self, game_id: &str) -> PathBuf {
        self.root.join("games").join(game_id)
    }

    /// The folder holding a mod's files, laid out as the game folder expects.
    pub fn files_dir(&self, game_id: &str, mod_id: &str) -> PathBuf {
        self.game_dir(game_id)
            .join("mods")
            .join(mod_id)
            .join("files")
    }

    /// A folder of the store set aside for `purpose` in one game.
    pub fn work_dir(&self, game_id: &str, purpose: &str) -> PathBuf {
        self.game_dir(game_id).join(purpose)
    }

    /// Unpacks a downloaded archive and adds it to the game's mods, switched
    /// on and at the highest priority. Knowing where the game is installed
    /// lets more archive layouts be recognised.
    pub fn install(
        &self,
        game: &GameDef,
        install_dir: Option<&Path>,
        archive: &Path,
    ) -> Result<Mod, StoreError> {
        let game_dir = self.game_dir(&game.id);
        let mods_dir = game_dir.join("mods");
        std::fs::create_dir_all(&mods_dir).map_err(io("cannot create", &mods_dir))?;

        // Unpacked inside the store, so moving the files into place is a
        // rename and never a copy across drives. Removed again when dropped,
        // whether or not the install succeeds.
        let staging = tempfile::Builder::new()
            .prefix("installing-")
            .tempdir_in(&game_dir)
            .map_err(io("cannot create a folder in", &game_dir))?;
        archive::extract(archive, staging.path())?;
        let placement = layout::place(staging.path(), &game.root_markers, install_dir)?;

        let file_name = archive
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let name = display_name(&archive.file_stem().unwrap_or_default().to_string_lossy());
        let installed = Mod {
            id: free_id(&mods_dir, &name),
            name,
            source: Source::Local { file_name },
            enabled: true,
        };

        let mod_dir = mods_dir.join(&installed.id);
        std::fs::create_dir(&mod_dir).map_err(io("cannot create", &mod_dir))?;
        let described = toml::to_string(&ModFile {
            name: &installed.name,
            source: &installed.source,
        })
        .expect("a mod's description is always valid TOML");
        let files = mod_dir.join("files").join(&placement.under);
        let parent = files.parent().expect("inside the mod's folder");
        let result = std::fs::create_dir_all(parent)
            .and_then(|()| std::fs::rename(&placement.source, &files))
            .map_err(io("cannot move the mod's files into", &mod_dir))
            // Written last: a folder without it is an unfinished install.
            .and_then(|()| {
                let path = mod_dir.join("mod.toml");
                std::fs::write(&path, described).map_err(io("cannot write", &path))
            });
        if let Err(error) = result {
            std::fs::remove_dir_all(&mod_dir)
                .map_err(io("cannot remove the unfinished install", &mod_dir))?;
            return Err(error);
        }
        Ok(installed)
    }

    /// The game's installed mods from lowest to highest priority: where two
    /// mods change the same file, the later one wins. Mods the profile does
    /// not list yet (fresh installs) come last, switched on.
    pub fn mods(&self, game_id: &str) -> Result<Vec<Mod>, StoreError> {
        let mods_dir = self.game_dir(game_id).join("mods");
        let entries = match std::fs::read_dir(&mods_dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(io("cannot list", &mods_dir)(e)),
        };
        let mut installed = Vec::new();
        for entry in entries {
            let entry = entry.map_err(io("cannot list", &mods_dir))?;
            let path = entry.path().join("mod.toml");
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                // An install that was cut short; it never became a mod.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io("cannot read", &path)(e)),
            };
            let mut found: Mod =
                toml::from_str(&text).map_err(|source| StoreError::BadFile { path, source })?;
            found.id = entry.file_name().to_string_lossy().into_owned();
            found.enabled = true;
            installed.push(found);
        }
        installed
            .sort_by(|a, b| (a.name.to_lowercase(), &a.id).cmp(&(b.name.to_lowercase(), &b.id)));

        let mut ordered = Vec::with_capacity(installed.len());
        for entry in self.profile(game_id)?.mods {
            if let Some(at) = installed.iter().position(|m| m.id == entry.id) {
                let mut listed = installed.remove(at);
                listed.enabled = entry.enabled;
                ordered.push(listed);
            }
        }
        ordered.extend(installed);
        Ok(ordered)
    }

    /// Saves the priority order and switches: `order` lists mod ids from
    /// lowest to highest priority, each with whether it is switched on.
    pub fn set_order(&self, game_id: &str, order: &[(String, bool)]) -> Result<(), StoreError> {
        let profile = Profile {
            mods: order
                .iter()
                .map(|(id, enabled)| ProfileEntry {
                    id: id.clone(),
                    enabled: *enabled,
                })
                .collect(),
        };
        let game_dir = self.game_dir(game_id);
        std::fs::create_dir_all(&game_dir).map_err(io("cannot create", &game_dir))?;
        let path = game_dir.join("profile.toml");
        let text = toml::to_string(&profile).expect("a profile is always valid TOML");
        std::fs::write(&path, text).map_err(io("cannot write", &path))
    }

    /// Deletes an installed mod and its files.
    pub fn remove(&self, game_id: &str, mod_id: &str) -> Result<(), StoreError> {
        // Matched against what is installed, so an id can never name a path
        // outside the store.
        let mods = self.mods(game_id)?;
        if !mods.iter().any(|m| m.id == mod_id) {
            return Err(StoreError::NoSuchMod(mod_id.to_owned()));
        }
        let mod_dir = self.game_dir(game_id).join("mods").join(mod_id);
        std::fs::remove_dir_all(&mod_dir).map_err(io("cannot delete", &mod_dir))?;
        // Dropped from the profile too, or installing the mod again would
        // bring back its old place and switch.
        let kept: Vec<(String, bool)> = mods
            .into_iter()
            .filter(|m| m.id != mod_id)
            .map(|m| (m.id, m.enabled))
            .collect();
        self.set_order(game_id, &kept)
    }

    fn profile(&self, game_id: &str) -> Result<Profile, StoreError> {
        let path = self.game_dir(game_id).join("profile.toml");
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                toml::from_str(&text).map_err(|source| StoreError::BadFile { path, source })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Profile::default()),
            Err(e) => Err(io("cannot read", &path)(e)),
        }
    }
}

/// A mod's name from its download's file name, without what Nexus Mods adds
/// to it: either `-<mod id>-<version, dashed>-<upload time>`, or
/// ` <mod id> <version> <upload date> <code>`.
fn display_name(file_stem: &str) -> String {
    let is_version_part = |part: &str| part.len() <= 6 && part.bytes().any(|b| b.is_ascii_digit());
    let without_version = |mut parts: Vec<&str>, joint: &str| {
        while parts.len() > 1 && parts.last().copied().is_some_and(is_version_part) {
            parts.pop();
        }
        parts.join(joint)
    };

    let mut dashed: Vec<&str> = file_stem.split('-').collect();
    let is_upload_time = |part: &str| part.len() >= 9 && part.bytes().all(|b| b.is_ascii_digit());
    if dashed.len() > 2 && dashed.last().copied().is_some_and(is_upload_time) {
        dashed.pop();
        return without_version(dashed, "-");
    }
    let spaced: Vec<&str> = file_stem.split(' ').collect();
    // An upload date looks like `2026-09-29T22-47Z`.
    let is_upload_date = |part: &&str| {
        part.len() == 17
            && part.ends_with('Z')
            && part.as_bytes()[10] == b'T'
            && part.as_bytes()[4] == b'-'
    };
    if let Some(at) = spaced.iter().position(is_upload_date).filter(|at| *at > 0) {
        return without_version(spaced[..at].to_vec(), " ");
    }
    file_stem.to_owned()
}

/// A folder name for a mod called `name` that nothing in `mods_dir` uses yet.
fn free_id(mods_dir: &Path, name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug = if slug.is_empty() {
        "mod".to_owned()
    } else {
        slug
    };
    (1..)
        .map(|n| {
            if n == 1 {
                slug.clone()
            } else {
                format!("{slug}-{n}")
            }
        })
        .find(|id| !mods_dir.join(id).exists())
        .expect("some number is always free")
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn installs_orders_and_removes_mods() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Better Doors-12-1-0-1703755282.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("Better Doors v1/readme.txt", options)
            .unwrap();
        zip.start_file("Better Doors v1/data/NativePC/arc/door.arc", options)
            .unwrap();
        zip.write_all(b"arc").unwrap();
        zip.finish().unwrap();

        let game = GameDef {
            root_markers: vec!["game.exe".into(), "nativePC".into()],
            ..crate::bundled_games().unwrap().remove(0)
        };
        let store = Store::at(dir.path().join("store"));
        let first = store.install(&game, None, &archive).unwrap();
        let second = store.install(&game, None, &archive).unwrap();

        // The wrapper folders are gone: the files sit at the game root.
        assert_eq!(first.name, "Better Doors");
        assert_eq!(
            display_name("BhdTool 114 1.6 2026-09-29T22-47Z 37ApROwwQ"),
            "BhdTool"
        );
        assert_eq!(first.id, "better-doors");
        assert_eq!(second.id, "better-doors-2");
        let door = store
            .files_dir(&game.id, &first.id)
            .join("NativePC/arc/door.arc");
        assert_eq!(std::fs::read(door).unwrap(), b"arc");
        assert_eq!(
            store.mods(&game.id).unwrap(),
            [first.clone(), second.clone()]
        );
        // Nothing of the unpacking is left behind.
        let game_dir = dir.path().join("store/games").join(&game.id);
        assert_eq!(std::fs::read_dir(game_dir).unwrap().count(), 1);

        // The saved order and switches come back, and a removed mod is gone.
        store
            .set_order(
                &game.id,
                &[(second.id.clone(), false), (first.id.clone(), true)],
            )
            .unwrap();
        let listed = store.mods(&game.id).unwrap();
        assert_eq!(
            (listed[0].id.as_str(), listed[0].enabled),
            (second.id.as_str(), false)
        );
        store.remove(&game.id, &second.id).unwrap();
        assert_eq!(store.mods(&game.id).unwrap(), std::slice::from_ref(&first));
        // Installed again it is a fresh mod: last, and switched on.
        let again = store.install(&game, None, &archive).unwrap();
        assert_eq!(store.mods(&game.id).unwrap(), [first, again]);
        assert!(store.remove(&game.id, "../..").is_err());
    }
}
