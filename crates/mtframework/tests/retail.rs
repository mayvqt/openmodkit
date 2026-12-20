//! Checks the archive code against a real game install. Ignored by default,
//! because it needs the game's files and takes minutes:
//!
//!     OPENMODKIT_ARC_DIR=<game folder>/nativePC \
//!         cargo test --release -p openmodkit-mtframework --test retail -- --ignored

use std::path::{Path, PathBuf};

use openmodkit_mtframework::arc;

fn archives(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()))
    {
        let path = entry.unwrap().path();
        if path.is_dir() {
            archives(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "arc") {
            found.push(path);
        }
    }
}

#[test]
#[ignore = "needs OPENMODKIT_ARC_DIR pointing at a game's nativePC folder"]
fn every_retail_archive_survives_a_rewrite() {
    let dir = std::env::var("OPENMODKIT_ARC_DIR")
        .expect("set OPENMODKIT_ARC_DIR to a game's nativePC folder");
    let mut found = Vec::new();
    archives(Path::new(&dir), &mut found);
    assert!(!found.is_empty(), "no .arc files under {dir}");

    for path in found {
        let bytes = std::fs::read(&path).unwrap();
        let entries = arc::read(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let rewritten = arc::write(&entries).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(
            arc::read(&rewritten).unwrap() == entries,
            "{}: rewriting changed its contents",
            path.display()
        );
    }
}
