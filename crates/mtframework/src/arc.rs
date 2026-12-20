//! `.arc` archives: a table of named, zlib-compressed files.
//!
//! The layout here (version 7, 64-byte names, as used by the PC releases)
//! comes from community tools and has not yet been checked against the retail
//! RE HD archives. Verify before trusting `write` output in a game folder.

use std::io::{Read, Write};

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};

const MAGIC: &[u8; 4] = b"ARC\0";
const VERSION: u16 = 7;
const HEADER_LEN: usize = 8;
const NAME_LEN: usize = 64;
const ENTRY_LEN: usize = NAME_LEN + 16;
/// The top three bits of the size field are flags, not size.
const SIZE_MASK: u32 = 0x1FFF_FFFF;
const SIZE_FLAGS: u32 = 0x4000_0000;

/// One file inside an archive, decompressed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Backslash-separated path without an extension.
    pub path: String,
    /// Identifies the file's type; the engine uses it in place of an extension.
    pub type_hash: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, thiserror::Error)]
pub enum ArcError {
    #[error("not an MT Framework archive (bad magic)")]
    BadMagic,
    #[error("archive version {0} is not supported (expected {VERSION})")]
    UnsupportedVersion(u16),
    #[error("archive is truncated: {what} runs past the end of the file")]
    Truncated { what: String },
    #[error("entry `{path}` does not decompress: {source}")]
    Decompress {
        path: String,
        source: std::io::Error,
    },
    #[error("entry `{path}` decompressed to {actual} bytes, its table entry says {expected}")]
    SizeMismatch {
        path: String,
        expected: usize,
        actual: usize,
    },
    #[error("entry path `{0}` does not fit in {NAME_LEN} bytes")]
    PathTooLong(String),
    #[error("archive would exceed a format limit: {0}")]
    TooLarge(&'static str),
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

pub fn read(bytes: &[u8]) -> Result<Vec<Entry>, ArcError> {
    if bytes.len() < HEADER_LEN || &bytes[..4] != MAGIC {
        return Err(ArcError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != VERSION {
        return Err(ArcError::UnsupportedVersion(version));
    }
    let count = usize::from(u16::from_le_bytes([bytes[6], bytes[7]]));
    let table = bytes
        .get(HEADER_LEN..HEADER_LEN + count * ENTRY_LEN)
        .ok_or_else(|| ArcError::Truncated {
            what: "the file table".into(),
        })?;

    let mut entries = Vec::with_capacity(count);
    for raw in table.as_chunks::<ENTRY_LEN>().0 {
        let name = &raw[..NAME_LEN];
        let name_end = name.iter().position(|&b| b == 0).unwrap_or(NAME_LEN);
        let path = String::from_utf8_lossy(&name[..name_end]).into_owned();
        let type_hash = u32_at(raw, NAME_LEN);
        let compressed_len = u32_at(raw, NAME_LEN + 4) as usize;
        let expected = (u32_at(raw, NAME_LEN + 8) & SIZE_MASK) as usize;
        let offset = u32_at(raw, NAME_LEN + 12) as usize;

        let compressed = offset
            .checked_add(compressed_len)
            .and_then(|end| bytes.get(offset..end))
            .ok_or_else(|| ArcError::Truncated {
                what: format!("entry `{path}`"),
            })?;
        let mut data = Vec::with_capacity(expected);
        ZlibDecoder::new(compressed)
            .read_to_end(&mut data)
            .map_err(|source| ArcError::Decompress {
                path: path.clone(),
                source,
            })?;
        if data.len() != expected {
            return Err(ArcError::SizeMismatch {
                path,
                expected,
                actual: data.len(),
            });
        }
        entries.push(Entry {
            path,
            type_hash,
            data,
        });
    }
    Ok(entries)
}

pub fn write(entries: &[Entry]) -> Result<Vec<u8>, ArcError> {
    let count =
        u16::try_from(entries.len()).map_err(|_| ArcError::TooLarge("more than 65535 entries"))?;
    let mut table = Vec::with_capacity(entries.len() * ENTRY_LEN);
    let mut body = Vec::new();
    let body_start = HEADER_LEN + entries.len() * ENTRY_LEN;

    for entry in entries {
        // One byte is kept for the terminating NUL.
        if entry.path.len() >= NAME_LEN {
            return Err(ArcError::PathTooLong(entry.path.clone()));
        }
        let size = u32::try_from(entry.data.len())
            .ok()
            .filter(|size| *size <= SIZE_MASK)
            .ok_or(ArcError::TooLarge("an entry larger than 512 MiB"))?;
        let offset = u32::try_from(body_start + body.len())
            .map_err(|_| ArcError::TooLarge("more than 4 GiB of data"))?;

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        // Writing into a Vec cannot fail.
        encoder.write_all(&entry.data).unwrap();
        let compressed = encoder.finish().unwrap();
        let compressed_len = u32::try_from(compressed.len())
            .map_err(|_| ArcError::TooLarge("more than 4 GiB of data"))?;

        let mut name = [0u8; NAME_LEN];
        name[..entry.path.len()].copy_from_slice(entry.path.as_bytes());
        table.extend_from_slice(&name);
        table.extend_from_slice(&entry.type_hash.to_le_bytes());
        table.extend_from_slice(&compressed_len.to_le_bytes());
        table.extend_from_slice(&(size | SIZE_FLAGS).to_le_bytes());
        table.extend_from_slice(&offset.to_le_bytes());
        body.extend_from_slice(&compressed);
    }

    let mut out = Vec::with_capacity(body_start + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Entry> {
        vec![
            Entry {
                path: r"model\pl\pl00".into(),
                type_hash: 0x58A1_5856,
                data: vec![7; 4096],
            },
            Entry {
                path: r"tex\empty".into(),
                type_hash: 0x241F_5DEB,
                data: Vec::new(),
            },
        ]
    }

    #[test]
    fn written_archive_reads_back() {
        let entries = sample();
        assert_eq!(read(&write(&entries).unwrap()).unwrap(), entries);
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(
            read(b"PK\x03\x04 not an arc"),
            Err(ArcError::BadMagic)
        ));
    }

    #[test]
    fn rejects_cut_off_archive() {
        let bytes = write(&sample()).unwrap();
        assert!(matches!(
            read(&bytes[..bytes.len() - 4]),
            Err(ArcError::Truncated { .. } | ArcError::Decompress { .. })
        ));
    }

    #[test]
    fn rejects_overlong_path() {
        let entry = Entry {
            path: "a".repeat(NAME_LEN),
            type_hash: 0,
            data: Vec::new(),
        };
        assert!(matches!(write(&[entry]), Err(ArcError::PathTooLong(_))));
    }
}
