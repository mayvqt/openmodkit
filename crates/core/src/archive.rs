//! Unpacks the archive formats mods are distributed in.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0} is not a zip, 7z or rar archive")]
    UnknownFormat(PathBuf),
    #[error("cannot unpack {path}: {reason}")]
    Unpack { path: PathBuf, reason: String },
}

/// Unpacks `archive` into the folder `dest`. The format is taken from the
/// file's first bytes, since downloads are often misnamed. Every library used
/// here keeps entries inside `dest` whatever their names say.
pub fn extract(archive: &Path, dest: &Path) -> Result<(), ArchiveError> {
    let read_error = |source| ArchiveError::Read {
        path: archive.to_owned(),
        source,
    };
    let unpack_error = |reason: String| ArchiveError::Unpack {
        path: archive.to_owned(),
        reason,
    };

    let mut file = File::open(archive).map_err(read_error)?;
    let mut magic = [0u8; 6];
    let read = file.read(&mut magic).map_err(read_error)?;

    match &magic[..read] {
        [b'P', b'K', ..] => zip::ZipArchive::new(File::open(archive).map_err(read_error)?)
            .and_then(|mut zip| zip.extract(dest))
            .map_err(|e| unpack_error(e.to_string())),
        [b'7', b'z', 0xBC, 0xAF, 0x27, 0x1C] => {
            sevenz_rust2::decompress_file(archive, dest).map_err(|e| unpack_error(e.to_string()))
        }
        [b'R', b'a', b'r', b'!', ..] => rars::ArchiveReader::read_path(archive)
            .and_then(|rar| rar.extract_to_dir(dest, &rars::ExtractDirOptions::default()))
            .map(drop)
            .map_err(|e| unpack_error(e.to_string())),
        _ => Err(ArchiveError::UnknownFormat(archive.to_owned())),
    }
}
