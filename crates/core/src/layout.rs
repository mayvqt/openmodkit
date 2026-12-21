//! Works out where an unpacked mod's files belong in the game folder.

use std::path::{Path, PathBuf};

/// How deep into the game folder to look for a folder a mod lines up with.
const GAME_DEPTH: usize = 4;

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot tell where this mod's files belong in the game folder; it contains: {}", .0.join(", "))]
    Unknown(Vec<String>),
}

/// Which part of an unpacked mod to keep, and where it goes.
#[derive(Debug, PartialEq, Eq)]
pub struct Placement {
    /// The folder inside the unpacked mod whose contents are the mod's files.
    pub source: PathBuf,
    /// The folder they belong in, relative to the game folder; empty for the
    /// game folder itself.
    pub under: PathBuf,
}

/// Lines an unpacked mod up with the game. Tried in order, shallowest folder
/// of the mod first each time:
/// 1. a folder holding one of the game's `root_markers` is the game folder;
/// 2. a folder sharing a sub-folder name with some folder of the installed
///    game belongs there (a mod that starts inside `nativePC`, say);
/// 3. a folder holding a DLL is the game folder, where mods put them beside
///    the executable.
pub fn place(
    unpacked: &Path,
    root_markers: &[String],
    install_dir: Option<&Path>,
) -> Result<Placement, LayoutError> {
    let mod_dirs = folders(unpacked, usize::MAX)?;
    let at_root = |source: &Path| Placement {
        source: source.to_owned(),
        under: PathBuf::new(),
    };

    for (dir, names) in &mod_dirs {
        if names
            .iter()
            .any(|(name, _)| root_markers.iter().any(|m| m.eq_ignore_ascii_case(name)))
        {
            return Ok(at_root(dir));
        }
    }
    if let Some(install_dir) = install_dir {
        let game_dirs = folders(install_dir, GAME_DEPTH)?;
        for (dir, names) in &mod_dirs {
            let shares_a_folder = |game_names: &Vec<(String, bool)>| {
                names.iter().any(|(name, is_dir)| {
                    *is_dir
                        && game_names
                            .iter()
                            .any(|(other, d)| *d && other.eq_ignore_ascii_case(name))
                })
            };
            if let Some((game_dir, _)) = game_dirs
                .iter()
                .find(|(_, game_names)| shares_a_folder(game_names))
            {
                return Ok(Placement {
                    source: dir.clone(),
                    under: game_dir
                        .strip_prefix(install_dir)
                        .expect("found under the game folder")
                        .to_owned(),
                });
            }
        }
    }
    for (dir, names) in &mod_dirs {
        let is_dll = |name: &str| {
            Path::new(name)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
        };
        if names.iter().any(|(name, is_dir)| !is_dir && is_dll(name)) {
            return Ok(at_root(dir));
        }
    }
    let top = mod_dirs
        .into_iter()
        .next()
        .map(|(_, names)| names)
        .unwrap_or_default();
    Err(LayoutError::Unknown(
        top.into_iter().map(|(name, _)| name).collect(),
    ))
}

/// Every folder from `top` down to `depth` levels below it, shallowest first,
/// each with the names in it and whether each name is a folder.
#[allow(clippy::type_complexity)]
fn folders(top: &Path, depth: usize) -> Result<Vec<(PathBuf, Vec<(String, bool)>)>, LayoutError> {
    let mut found = Vec::new();
    let mut level = vec![top.to_owned()];
    for _ in 0..=depth {
        let mut next = Vec::new();
        for dir in level {
            let read_error = |source| LayoutError::Read {
                path: dir.clone(),
                source,
            };
            let mut names = Vec::new();
            for entry in std::fs::read_dir(&dir).map_err(read_error)? {
                let entry = entry.map_err(read_error)?;
                let is_dir = entry.path().is_dir();
                if is_dir {
                    next.push(entry.path());
                }
                names.push((entry.file_name().to_string_lossy().into_owned(), is_dir));
            }
            names.sort();
            found.push((dir, names));
        }
        if next.is_empty() {
            break;
        }
        next.sort();
        level = next;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(top: &Path, files: &[&str]) {
        for file in files {
            let path = top.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
    }

    #[test]
    fn lines_mods_up_with_the_game() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        tree(
            &game,
            &[
                "game.exe",
                "nativePC/arc/room/r1.arc",
                "nativePC/sound/bgm.sngw",
            ],
        );
        let markers = ["game.exe".to_owned(), "nativePC".to_owned()];
        let placed = |name: &str, files: &[&str]| {
            let unpacked = dir.path().join(name);
            tree(&unpacked, files);
            place(&unpacked, &markers, Some(&game)).map(|p| {
                (
                    p.source.strip_prefix(&unpacked).unwrap().to_owned(),
                    p.under,
                )
            })
        };

        // Wrapped in the author's own folder, with the game's folder inside.
        assert_eq!(
            placed(
                "wrapped",
                &["Mod v2/readme.txt", "Mod v2/NATIVEPC/arc/x.arc"]
            )
            .unwrap(),
            ("Mod v2".into(), "".into())
        );
        // Starting partway down the game's tree.
        assert_eq!(
            placed("partial", &["ARC/room/r1.arc"]).unwrap(),
            ("".into(), "nativePC".into())
        );
        // A library that sits beside the executable.
        assert_eq!(
            placed("dll", &["bin/hook.dll", "bin/hook.json"]).unwrap(),
            ("bin".into(), "".into())
        );
        assert!(matches!(
            placed("unknown", &["notes.txt"]),
            Err(LayoutError::Unknown(_))
        ));
    }
}
