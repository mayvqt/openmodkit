//! Builds the merged copy of an archive that several mods replace, and keeps
//! it so an unchanged set of mods is not merged again on every launch.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use openmodkit_mtframework::{arc, merge};
use serde::{Deserialize, Serialize};

use crate::plan::{Conflict, PlanError, Provider, io};

pub(crate) struct Merged {
    pub file: PathBuf,
    pub conflicts: Vec<Conflict>,
}

/// What is kept beside a built archive: the conflicts found while merging.
#[derive(Default, Deserialize, Serialize)]
struct Notes {
    #[serde(default)]
    conflicts: Vec<Conflict>,
}

/// Merges every mod's version of the archive at `path` (relative to the game
/// folder) over the `vanilla` one, into `built_dir`.
pub(crate) fn build(
    path: &Path,
    vanilla: &Path,
    versions: &[Provider],
    built_dir: &Path,
) -> Result<Merged, PlanError> {
    let name = fingerprint(path, vanilla, versions)?;
    let file = built_dir.join(format!("{name}.arc"));
    let notes_file = built_dir.join(format!("{name}.toml"));

    // The notes are written last, so their presence means the build finished.
    if let Ok(text) = std::fs::read_to_string(&notes_file) {
        let notes: Notes = toml::from_str(&text).map_err(|source| PlanError::BadFile {
            path: notes_file.clone(),
            source,
        })?;
        return Ok(Merged {
            file,
            conflicts: notes.conflicts,
        });
    }

    let original = read(vanilla)?;
    let mut changes = Vec::with_capacity(versions.len());
    for version in versions {
        changes.push(merge::diff(&original, &read(&version.file)?));
    }
    let layers: Vec<(&str, &[merge::Change])> = versions
        .iter()
        .zip(&changes)
        .map(|(version, changes)| (version.mod_name, changes.as_slice()))
        .collect();
    let merged = merge::merge(&original, &layers);

    let conflicts: Vec<Conflict> = merged
        .conflicts
        .into_iter()
        .map(|conflict| Conflict {
            path: format!("{}: {}", path.display(), conflict.path),
            mods: conflict.mods,
        })
        .collect();
    let bytes = arc::write(&merged.entries).map_err(|source| PlanError::Archive {
        path: path.to_owned(),
        source,
    })?;
    std::fs::create_dir_all(built_dir).map_err(io("cannot create", built_dir))?;
    std::fs::write(&file, bytes).map_err(io("cannot write", &file))?;
    let notes = Notes {
        conflicts: conflicts.clone(),
    };
    let text = toml::to_string(&notes).expect("conflicts are always valid TOML");
    std::fs::write(&notes_file, text).map_err(io("cannot write", &notes_file))?;
    Ok(Merged { file, conflicts })
}

/// Deletes built archives that the current plan no longer uses.
pub(crate) fn forget_unused(built_dir: &Path, used: &[PathBuf]) -> Result<(), PlanError> {
    let entries = match std::fs::read_dir(built_dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io("cannot list", built_dir)(e)),
    };
    for entry in entries {
        let path = entry.map_err(io("cannot list", built_dir))?.path();
        if !used
            .iter()
            .any(|file| file.with_extension("") == path.with_extension(""))
        {
            std::fs::remove_file(&path).map_err(io("cannot delete", &path))?;
        }
    }
    Ok(())
}

fn read(file: &Path) -> Result<Vec<arc::Entry>, PlanError> {
    let bytes = std::fs::read(file).map_err(io("cannot read", file))?;
    arc::read(&bytes).map_err(|source| PlanError::Archive {
        path: file.to_owned(),
        source,
    })
}

/// A name that changes whenever the archive, any mod's version of it, or the
/// mods' order does.
fn fingerprint(path: &Path, vanilla: &Path, versions: &[Provider]) -> Result<String, PlanError> {
    let mut hasher = std::hash::DefaultHasher::new();
    path.hash(&mut hasher);
    for file in std::iter::once(vanilla).chain(versions.iter().map(|v| v.file.as_path())) {
        let meta = std::fs::metadata(file).map_err(io("cannot read", file))?;
        file.hash(&mut hasher);
        meta.len().hash(&mut hasher);
        meta.modified()
            .map_err(io("cannot read the date of", file))?
            .hash(&mut hasher);
    }
    Ok(format!("{:016x}", hasher.finish()))
}
