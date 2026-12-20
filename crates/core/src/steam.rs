//! Finds games installed through Steam.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
#[error("cannot read {path}: {source}")]
pub struct SteamError {
    path: PathBuf,
    source: std::io::Error,
}

/// The folder a Steam game is installed in, or `None` if Steam does not have
/// it installed in any of its libraries.
pub fn install_dir(app_id: u32) -> Result<Option<PathBuf>, SteamError> {
    for root in steam_roots() {
        let Some(libraries) = read_if_present(&root.join("steamapps/libraryfolders.vdf"))? else {
            continue;
        };
        for library in values(&libraries, "path") {
            let steamapps = Path::new(&library).join("steamapps");
            let Some(manifest) =
                read_if_present(&steamapps.join(format!("appmanifest_{app_id}.acf")))?
            else {
                continue;
            };
            // A manifest can outlive its files, for example on an unplugged drive.
            let found = values(&manifest, "installdir")
                .into_iter()
                .map(|name| steamapps.join("common").join(name))
                .find(|dir| dir.is_dir());
            if found.is_some() {
                return Ok(found);
            }
        }
    }
    Ok(None)
}

fn read_if_present(path: &Path) -> Result<Option<String>, SteamError> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(SteamError {
            path: path.to_owned(),
            source,
        }),
    }
}

/// Every value stored under `key` in one of Steam's text files, which hold
/// one `"key" "value"` pair per line with backslashes doubled.
fn values(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.trim().split('"');
            (parts.next() == Some("") && parts.next() == Some(key)).then_some(())?;
            parts.next()?;
            Some(parts.next()?.replace(r"\\", r"\"))
        })
        .collect()
}

#[cfg(not(windows))]
fn steam_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    // The first two are usually the same folder through a symlink; the search
    // stops at the first match, so the repeat costs nothing.
    vec![
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]
}

#[cfg(windows)]
fn steam_roots() -> Vec<PathBuf> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};

    // Absent when Steam is not installed, which simply means no games found.
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .and_then(|key| key.get_value::<String, _>("SteamPath"))
        .map(|path| vec![PathBuf::from(path)])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::values;

    #[test]
    fn reads_library_paths_from_steam_files() {
        let text = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Games\\\\Steam Library\"\n\t\t\"label\"\t\t\"\"\n\t}\n}\n";
        assert_eq!(values(text, "path"), [r"D:\Games\Steam Library"]);
    }
}
