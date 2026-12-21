//! Works out which folder of an unpacked mod lines up with the game folder.

use std::path::{Path, PathBuf};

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

/// The folder inside `unpacked` whose contents belong directly in the game
/// folder. That is the shallowest folder holding something named like one of
/// the game's `root_markers`; failing that, the shallowest folder holding a
/// DLL, which mods place beside the game's executable.
pub fn find_root(unpacked: &Path, root_markers: &[String]) -> Result<PathBuf, LayoutError> {
    let mut first_with_dll = None;
    // Breadth first, so a marker deep inside a mod's own data is not mistaken
    // for the game root.
    let mut level = vec![unpacked.to_owned()];
    while !level.is_empty() {
        let mut next = Vec::new();
        for dir in level {
            let mut has_dll = false;
            for name in names(&dir)? {
                if root_markers
                    .iter()
                    .any(|marker| marker.eq_ignore_ascii_case(&name))
                {
                    return Ok(dir);
                }
                let path = dir.join(&name);
                if path.is_dir() {
                    next.push(path);
                } else if path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
                {
                    has_dll = true;
                }
            }
            if has_dll && first_with_dll.is_none() {
                first_with_dll = Some(dir);
            }
        }
        level = next;
    }
    match first_with_dll {
        Some(dir) => Ok(dir),
        None => Err(LayoutError::Unknown(names(unpacked)?)),
    }
}

fn names(dir: &Path) -> Result<Vec<String>, LayoutError> {
    let read_error = |source| LayoutError::Read {
        path: dir.to_owned(),
        source,
    };
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(read_error)? {
        names.push(
            entry
                .map_err(read_error)?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    names.sort();
    Ok(names)
}
