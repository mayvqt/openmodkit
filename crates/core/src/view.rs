//! The plan as real folders: what a virtual file system lays over the game.

use std::path::PathBuf;

use crate::links::{self, LinkError};
use crate::plan::Plan;
use crate::store::Store;

pub(crate) struct View {
    /// The plan's files, laid out as the game folder expects. They are links
    /// to the store's files, so the view costs no disk space.
    pub files: PathBuf,
    /// Where files the game writes into its own folder land; kept between runs.
    pub written: PathBuf,
}

/// Builds the view for one launch, replacing the previous launch's.
pub(crate) fn build(store: &Store, game_id: &str, plan: &Plan) -> Result<View, LinkError> {
    let files = store.work_dir(game_id, "view");
    match std::fs::remove_dir_all(&files) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(links::io("cannot clear", &files)(e)),
    }
    let written = store.work_dir(game_id, "overwrite");
    for dir in [&files, &written] {
        std::fs::create_dir_all(dir).map_err(links::io("cannot create", dir))?;
    }
    for (path, source) in &plan.files {
        links::place(source, &files.join(path))?;
    }
    Ok(View { files, written })
}
