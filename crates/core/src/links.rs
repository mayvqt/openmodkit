//! Puts a plan's files into the real game folder and takes them out again,
//! for systems where the game folder cannot be overlaid.
//!
//! Everything done to the game folder is recorded in `.openmodkit` inside it
//! before it happens, so `purge` can undo a deployment that was cut short.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::plan::Plan;

const STATE_DIR: &str = ".openmodkit";

#[derive(Default, Deserialize, Serialize)]
struct Manifest {
    /// Files put into the game folder.
    #[serde(default)]
    placed: Vec<PathBuf>,
    /// Those of `placed` that took a vanilla file's place; the vanilla file
    /// waits under `.openmodkit/vanilla`.
    #[serde(default)]
    replaced: Vec<PathBuf>,
    /// Folders made to hold placed files, parents before children.
    #[serde(default)]
    created_dirs: Vec<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("{action} {path}: {source}")]
    Io {
        action: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} is damaged, so the game folder cannot be restored automatically: {source}")]
    BadManifest {
        path: PathBuf,
        source: toml::de::Error,
    },
}

pub(crate) fn io(action: &'static str, path: &Path) -> impl FnOnce(std::io::Error) -> LinkError {
    let path = path.to_owned();
    move |source| LinkError::Io {
        action,
        path,
        source,
    }
}

/// Makes the game folder match `plan`, first undoing any earlier deployment.
pub fn deploy(plan: &Plan, install_dir: &Path) -> Result<(), LinkError> {
    purge(install_dir)?;
    if plan.files.is_empty() {
        return Ok(());
    }

    let mut manifest = Manifest::default();
    for path in plan.files.keys() {
        manifest.placed.push(path.clone());
        if install_dir.join(path).exists() {
            manifest.replaced.push(path.clone());
        }
        let mut missing: Vec<&Path> = path
            .ancestors()
            .skip(1)
            .filter(|dir| !dir.as_os_str().is_empty() && !install_dir.join(dir).exists())
            .collect();
        missing.reverse();
        for dir in missing {
            if !manifest.created_dirs.iter().any(|known| known == dir) {
                manifest.created_dirs.push(dir.to_owned());
            }
        }
    }

    let state_dir = install_dir.join(STATE_DIR);
    std::fs::create_dir_all(&state_dir).map_err(io("cannot create", &state_dir))?;
    let manifest_file = state_dir.join("manifest.toml");
    let text = toml::to_string(&manifest).expect("a manifest is always valid TOML");
    std::fs::write(&manifest_file, text).map_err(io("cannot write", &manifest_file))?;

    for path in &manifest.replaced {
        let kept = state_dir.join("vanilla").join(path);
        let parent = kept.parent().expect("a kept file has a folder");
        std::fs::create_dir_all(parent).map_err(io("cannot create", parent))?;
        let target = install_dir.join(path);
        std::fs::rename(&target, &kept).map_err(io("cannot set aside", &target))?;
    }
    for (path, source) in &plan.files {
        place(source, &install_dir.join(path))?;
    }
    Ok(())
}

/// Removes everything `deploy` put into the game folder and puts the vanilla
/// files back. Does nothing if nothing is deployed.
pub fn purge(install_dir: &Path) -> Result<(), LinkError> {
    let state_dir = install_dir.join(STATE_DIR);
    let manifest_file = state_dir.join("manifest.toml");
    let manifest: Manifest = match std::fs::read_to_string(&manifest_file) {
        Ok(text) => toml::from_str(&text).map_err(|source| LinkError::BadManifest {
            path: manifest_file.clone(),
            source,
        })?,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io("cannot read", &manifest_file)(e)),
    };

    for path in &manifest.placed {
        let target = install_dir.join(path);
        if manifest.replaced.contains(path) {
            let kept = state_dir.join("vanilla").join(path);
            // No kept copy means the deployment stopped before touching this
            // file: what is in the game folder is still the vanilla one.
            if kept.exists() {
                remove_if_present(&target)?;
                std::fs::rename(&kept, &target).map_err(io("cannot put back", &target))?;
            }
        } else {
            remove_if_present(&target)?;
        }
    }
    for dir in manifest.created_dirs.iter().rev() {
        let dir = install_dir.join(dir);
        match std::fs::remove_dir(&dir) {
            Ok(()) => {}
            // Gone already, or the game has put files of its own in it.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty) => {}
            Err(e) => return Err(io("cannot remove", &dir)(e)),
        }
    }
    std::fs::remove_dir_all(&state_dir).map_err(io("cannot remove", &state_dir))
}

/// Makes `target` a hard link to `source`, or a copy where a link is not
/// possible (another drive, or a file system without links).
pub(crate) fn place(source: &Path, target: &Path) -> Result<(), LinkError> {
    let parent = target.parent().expect("a placed file has a folder");
    std::fs::create_dir_all(parent).map_err(io("cannot create", parent))?;
    if std::fs::hard_link(source, target).is_err() {
        std::fs::copy(source, target).map_err(io("cannot copy a mod file to", target))?;
    }
    Ok(())
}

fn remove_if_present(path: &Path) -> Result<(), LinkError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io("cannot remove", path)(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        let mut pending = vec![dir.to_owned()];
        while let Some(next) = pending.pop() {
            for entry in std::fs::read_dir(&next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    found.push((path.clone(), std::fs::read(path).unwrap()));
                }
            }
        }
        found.sort();
        found
    }

    #[test]
    fn purge_restores_the_game_folder_exactly() {
        let dir = tempfile::tempdir().unwrap();
        let install = dir.path().join("game");
        std::fs::create_dir_all(install.join("data")).unwrap();
        std::fs::write(install.join("data/a.arc"), b"vanilla").unwrap();
        std::fs::write(install.join("game.exe"), b"exe").unwrap();
        let before = snapshot(&install);

        let replacement = dir.path().join("a.arc");
        let addition = dir.path().join("new.dll");
        std::fs::write(&replacement, b"modded").unwrap();
        std::fs::write(&addition, b"dll").unwrap();
        let mut plan = Plan::default();
        plan.files.insert("data/a.arc".into(), replacement);
        plan.files.insert("extra/deep/new.dll".into(), addition);

        deploy(&plan, &install).unwrap();
        assert_eq!(
            std::fs::read(install.join("data/a.arc")).unwrap(),
            b"modded"
        );
        assert_eq!(
            std::fs::read(install.join("extra/deep/new.dll")).unwrap(),
            b"dll"
        );

        // Deploying again must not mistake the first deployment for vanilla.
        deploy(&plan, &install).unwrap();
        purge(&install).unwrap();
        assert_eq!(snapshot(&install), before);
        assert!(!install.join("extra").exists());
    }
}
