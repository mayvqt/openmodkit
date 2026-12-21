//! Decides what the game folder should hold with the switched-on mods applied.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::game::{Engine, GameDef};
use crate::merged_arc;
use crate::store::{Mod, Store, StoreError};

/// A file that several mods change in different ways.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Conflict {
    /// Path inside the game folder; for a file inside an archive, the
    /// archive's path, `: `, then the file's path inside it.
    pub path: String,
    /// Names of the mods involved, lowest priority first; the last one's
    /// version is used.
    pub mods: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Plan {
    /// Every file the mods add to or replace in the game folder: its path
    /// there, spelled as the game spells it, and the file to put there.
    pub files: BTreeMap<PathBuf, PathBuf>,
    pub conflicts: Vec<Conflict>,
}

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is not an archive this game can use: {source}")]
    Archive {
        path: PathBuf,
        source: openmodkit_mtframework::arc::ArcError,
    },
    #[error("{path} is damaged: {source}")]
    BadFile {
        path: PathBuf,
        source: toml::de::Error,
    },
}

pub(crate) fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> PlanError {
    let path = path.to_owned();
    move |source| PlanError::Io {
        action,
        path,
        source,
    }
}

/// One mod's version of a file.
pub(crate) struct Provider<'a> {
    pub mod_name: &'a str,
    pub file: PathBuf,
}

/// Works out the plan for a game installed in `install_dir`. Archives that
/// several mods replace are merged into the store's `built` folder.
pub fn plan(store: &Store, game: &GameDef, install_dir: &Path) -> Result<Plan, PlanError> {
    let mods: Vec<Mod> = store
        .mods(&game.id)?
        .into_iter()
        .filter(|m| m.enabled)
        .collect();

    let mut speller = Speller::new(install_dir);
    let mut providers: BTreeMap<PathBuf, Vec<Provider>> = BTreeMap::new();
    for installed in &mods {
        let files_dir = store.files_dir(&game.id, &installed.id);
        let mut files = Vec::new();
        walk(&files_dir, Path::new(""), &mut files)?;
        for relative in files {
            providers
                .entry(speller.spell(&relative)?)
                .or_default()
                .push(Provider {
                    mod_name: &installed.name,
                    file: files_dir.join(&relative),
                });
        }
    }

    let built_dir = store.work_dir(&game.id, "built");
    let mut plan = Plan::default();
    let mut built = Vec::new();
    for (path, mut versions) in providers {
        if versions.len() == 1 {
            plan.files.insert(path, versions.remove(0).file);
            continue;
        }
        let vanilla = install_dir.join(&path);
        let is_archive = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("arc"));
        if game.engine == Engine::Mtframework && is_archive && vanilla.is_file() {
            let merged = merged_arc::build(&path, &vanilla, &versions, &built_dir)?;
            plan.conflicts.extend(merged.conflicts);
            built.push(merged.file.clone());
            plan.files.insert(path, merged.file);
        } else {
            plan.conflicts.push(Conflict {
                path: path.to_string_lossy().into_owned(),
                mods: versions.iter().map(|v| v.mod_name.to_owned()).collect(),
            });
            let winner = versions.pop().expect("more than one version");
            plan.files.insert(path, winner.file);
        }
    }
    merged_arc::forget_unused(&built_dir, &built)?;
    Ok(plan)
}

/// Lists every file under `dir` as a path relative to it.
fn walk(dir: &Path, relative: &Path, found: &mut Vec<PathBuf>) -> Result<(), PlanError> {
    let here = dir.join(relative);
    for entry in std::fs::read_dir(&here).map_err(io("cannot list", &here))? {
        let entry = entry.map_err(io("cannot list", &here))?;
        let path = relative.join(entry.file_name());
        if entry.path().is_dir() {
            walk(dir, &path, found)?;
        } else {
            found.push(path);
        }
    }
    Ok(())
}

/// Spells mod paths the way the game folder does. Windows ignores case in
/// file names, so mods are careless about it; on Linux `NativePC` and
/// `nativePC` would otherwise become two folders.
struct Speller<'a> {
    game: &'a Path,
    /// Lower-cased relative path, to its settled spelling.
    settled: HashMap<String, PathBuf>,
    /// The names in each game folder looked at so far.
    listings: HashMap<PathBuf, Vec<String>>,
}

impl<'a> Speller<'a> {
    fn new(game: &'a Path) -> Self {
        Self {
            game,
            settled: HashMap::new(),
            listings: HashMap::new(),
        }
    }

    fn spell(&mut self, relative: &Path) -> Result<PathBuf, PlanError> {
        let mut spelled = PathBuf::new();
        let mut key = String::new();
        for part in relative.iter() {
            let part = part.to_string_lossy();
            key.push('/');
            key.push_str(&part.to_lowercase());
            if let Some(known) = self.settled.get(&key) {
                spelled = known.clone();
                continue;
            }
            // The game's own spelling wins; a name the game does not have
            // keeps the spelling of the first mod that brings it.
            let name = self
                .listing(&spelled)?
                .iter()
                .find(|name| name.to_lowercase() == part.to_lowercase())
                .cloned()
                .unwrap_or_else(|| part.into_owned());
            spelled.push(name);
            self.settled.insert(key.clone(), spelled.clone());
        }
        Ok(spelled)
    }

    fn listing(&mut self, relative: &Path) -> Result<&Vec<String>, PlanError> {
        if !self.listings.contains_key(relative) {
            let dir = self.game.join(relative);
            let mut names = Vec::new();
            match std::fs::read_dir(&dir) {
                Ok(entries) => {
                    for entry in entries {
                        let entry = entry.map_err(io("cannot list", &dir))?;
                        names.push(entry.file_name().to_string_lossy().into_owned());
                    }
                }
                // A folder only mods have.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(io("cannot list", &dir)(e)),
            }
            self.listings.insert(relative.to_owned(), names);
        }
        Ok(&self.listings[relative])
    }
}

#[cfg(test)]
mod tests {
    use openmodkit_mtframework::arc::{self, Entry};

    use super::*;

    fn entry(path: &str, data: &[u8]) -> Entry {
        Entry {
            path: path.into(),
            type_hash: 1,
            data: data.to_vec(),
        }
    }

    fn write(path: PathBuf, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn plans_loose_files_and_merges_shared_archives() {
        let dir = tempfile::tempdir().unwrap();
        let install = dir.path().join("game");
        let vanilla = [entry("a", b"a0"), entry("b", b"b0")];
        write(
            install.join("nativePC/arc/room.arc"),
            &arc::write(&vanilla).unwrap(),
        );

        let game = crate::bundled_games().unwrap().remove(0);
        let store = Store::at(dir.path().join("store"));
        // Two mods, installed by hand: each replaces the same archive, changing
        // a different file inside it, and both bring the same loose file.
        for (id, name, changed, spelling) in [
            (
                "one",
                "One",
                [entry("a", b"a1"), entry("b", b"b0")],
                "NATIVEPC/Arc",
            ),
            (
                "two",
                "Two",
                [entry("a", b"a0"), entry("b", b"b2")],
                "nativePC/arc",
            ),
        ] {
            let files = store.files_dir(&game.id, id);
            write(
                files.join(spelling).join("room.arc"),
                &arc::write(&changed).unwrap(),
            );
            write(files.join("tool.dll"), name.as_bytes());
            let described = format!(
                "name = \"{name}\"\nsource = {{ kind = \"local\", file_name = \"x.zip\" }}\n"
            );
            write(
                files.parent().unwrap().join("mod.toml"),
                described.as_bytes(),
            );
        }

        let plan = plan(&store, &game, &install).unwrap();

        let merged = &plan.files[Path::new("nativePC/arc/room.arc")];
        assert_eq!(
            arc::read(&std::fs::read(merged).unwrap()).unwrap(),
            [entry("a", b"a1"), entry("b", b"b2")]
        );
        assert_eq!(
            std::fs::read(&plan.files[Path::new("tool.dll")]).unwrap(),
            b"Two"
        );
        assert_eq!(plan.files.len(), 2);
        assert_eq!(
            plan.conflicts,
            [Conflict {
                path: "tool.dll".into(),
                mods: vec!["One".into(), "Two".into()],
            }]
        );
    }
}
