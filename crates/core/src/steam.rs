//! Finds games installed through Steam.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
#[error("cannot read {path}: {source}")]
pub struct SteamError {
    path: PathBuf,
    source: std::io::Error,
}

/// Where Steam has an app installed.
#[derive(Debug, Clone)]
pub struct Install {
    /// The app's own folder.
    pub dir: PathBuf,
    /// The `steamapps` folder of the library holding it.
    pub steamapps: PathBuf,
    /// Steam's own folder.
    pub steam_root: PathBuf,
}

/// Looks an app up in every Steam library; `None` if Steam does not have it
/// installed.
pub fn find(app_id: u32) -> Result<Option<Install>, SteamError> {
    for steam_root in steam_roots() {
        let Some(libraries) = read_if_present(&steam_root.join("steamapps/libraryfolders.vdf"))?
        else {
            continue;
        };
        for library in values(&libraries, "path") {
            let steamapps = Path::new(&library).join("steamapps");
            let manifest = steamapps.join(format!("appmanifest_{app_id}.acf"));
            let Some(manifest) = read_if_present(&manifest)? else {
                continue;
            };
            // A manifest can outlive its files, for example on an unplugged drive.
            let dir = values(&manifest, "installdir")
                .into_iter()
                .map(|name| steamapps.join("common").join(name))
                .find(|dir| dir.is_dir());
            if let Some(dir) = dir {
                return Ok(Some(Install {
                    dir,
                    steamapps,
                    steam_root,
                }));
            }
        }
    }
    Ok(None)
}

/// Steam's own artwork for an app, where its library cache has it. Present
/// for any game Steam has shown, installed or not.
#[derive(Debug, Default, serde::Serialize)]
pub struct Art {
    /// The wide picture behind a game's library page.
    pub hero: Option<PathBuf>,
    /// The game's title as a transparent picture.
    pub logo: Option<PathBuf>,
    /// The upright cover.
    pub cover: Option<PathBuf>,
}

pub fn art(app_id: u32) -> Art {
    let find = |name: &str| {
        steam_roots()
            .into_iter()
            .map(|root| {
                root.join("appcache/librarycache")
                    .join(app_id.to_string())
                    .join(name)
            })
            .find(|file| file.is_file())
    };
    Art {
        hero: find("library_hero.jpg"),
        logo: find("logo.png"),
        cover: find("library_600x900.jpg"),
    }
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
pub(crate) fn values(text: &str, key: &str) -> Vec<String> {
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
