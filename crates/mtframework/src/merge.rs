//! Combines several mods' versions of one archive into a single archive.
//!
//! Mods ship whole archives. Comparing each against the vanilla archive shows
//! which files inside it the mod really changes, so mods that touch different
//! files of the same archive can all be active.

use std::collections::{HashMap, HashSet};

use crate::arc::Entry;

/// One file a mod changes inside an archive. Files are told apart by path and
/// type together: the same path may hold several files of different types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub type_hash: u32,
    /// The mod's contents for the file, or `None` if the mod removes it.
    pub data: Option<Vec<u8>>,
}

/// A file that several mods change in different ways.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub type_hash: u32,
    /// The mods involved, lowest priority first; the last one's version is used.
    pub mods: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub entries: Vec<Entry>,
    pub conflicts: Vec<Conflict>,
}

type Key<'a> = (&'a str, u32);

fn key(entry: &Entry) -> Key<'_> {
    (&entry.path, entry.type_hash)
}

/// What `modded` changes relative to `vanilla`: files it adds or alters, in
/// its own order, then files it removes.
pub fn diff(vanilla: &[Entry], modded: &[Entry]) -> Vec<Change> {
    let original: HashMap<Key, &Entry> = vanilla.iter().map(|e| (key(e), e)).collect();
    let kept: HashSet<Key> = modded.iter().map(key).collect();

    let mut changes: Vec<Change> = modded
        .iter()
        .filter(|e| original.get(&key(e)).is_none_or(|v| v.data != e.data))
        .map(|e| Change {
            path: e.path.clone(),
            type_hash: e.type_hash,
            data: Some(e.data.clone()),
        })
        .collect();
    changes.extend(
        vanilla
            .iter()
            .filter(|e| !kept.contains(&key(e)))
            .map(|e| Change {
                path: e.path.clone(),
                type_hash: e.type_hash,
                data: None,
            }),
    );
    changes
}

/// Applies each mod's changes to `vanilla`. `layers` runs from lowest to
/// highest priority, and where mods disagree about a file the highest wins.
/// Vanilla files keep their order; added files follow in the order first seen.
pub fn merge(vanilla: &[Entry], layers: &[(&str, &[Change])]) -> Merged {
    // Per file, every mod that changes it, lowest priority first.
    let mut order: Vec<Key> = Vec::new();
    let mut by_file: HashMap<Key, Vec<(&str, &Change)>> = HashMap::new();
    for (mod_name, changes) in layers {
        for change in *changes {
            let file = (change.path.as_str(), change.type_hash);
            let claims = by_file.entry(file).or_default();
            if claims.is_empty() {
                order.push(file);
            }
            claims.push((mod_name, change));
        }
    }

    let mut entries = Vec::with_capacity(vanilla.len());
    for entry in vanilla {
        match by_file.get(&key(entry)).and_then(|claims| claims.last()) {
            None => entries.push(entry.clone()),
            Some((_, change)) => entries.extend(change.data.clone().map(|data| Entry {
                data,
                ..entry.clone()
            })),
        }
    }
    let original: HashSet<Key> = vanilla.iter().map(key).collect();
    let mut conflicts = Vec::new();
    for file in order {
        let claims = &by_file[&file];
        let (_, winner) = claims[claims.len() - 1];
        if !original.contains(&file)
            && let Some(data) = &winner.data
        {
            entries.push(Entry {
                path: winner.path.clone(),
                type_hash: winner.type_hash,
                data: data.clone(),
            });
        }
        // Mods that make the same change to a file do not conflict.
        if claims.iter().any(|(_, change)| change.data != winner.data) {
            conflicts.push(Conflict {
                path: winner.path.clone(),
                type_hash: winner.type_hash,
                mods: claims.iter().map(|(name, _)| name.to_string()).collect(),
            });
        }
    }
    Merged { entries, conflicts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, data: &[u8]) -> Entry {
        Entry {
            path: path.into(),
            type_hash: 1,
            data: data.to_vec(),
        }
    }

    #[test]
    fn mods_merge_per_file_and_disagreements_are_reported() {
        let vanilla = [entry("a", b"a0"), entry("b", b"b0"), entry("c", b"c0")];
        // `low` alters a and b and adds d; `high` alters b differently and removes c.
        let low = diff(
            &vanilla,
            &[
                entry("a", b"a1"),
                entry("b", b"b1"),
                entry("c", b"c0"),
                entry("d", b"d1"),
            ],
        );
        let high = diff(&vanilla, &[entry("a", b"a0"), entry("b", b"b2")]);

        let merged = merge(&vanilla, &[("low", &low), ("high", &high)]);

        assert_eq!(
            merged.entries,
            [entry("a", b"a1"), entry("b", b"b2"), entry("d", b"d1")]
        );
        assert_eq!(
            merged.conflicts,
            [Conflict {
                path: "b".into(),
                type_hash: 1,
                mods: vec!["low".into(), "high".into()],
            }]
        );
    }
}
