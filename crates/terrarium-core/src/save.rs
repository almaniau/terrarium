//! Versioned save files with checksum, atomic writes, and a rolling backup.
//!
//! Layout (little-endian):
//! ```text
//! b"TRRM" | format_version: u32 | body_len: u64 | crc32(body): u32 | body
//! ```
//! `body` is postcard-encoded `SaveV{format_version}`.
//!
//! Migration: postcard is not self-describing, so every past format needs its
//! own frozen type. Before changing the shape of anything reachable from
//! `SimState`, copy the current types into a `v1` module, bump
//! `FORMAT_VERSION`, and add a `1 => migrate_v1(..)` arm to `decode_body`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::sim::SimState;
use crate::world::WorldError;

pub const MAGIC: [u8; 4] = *b"TRRM";
pub const FORMAT_VERSION: u32 = 1;
const HEADER_LEN: usize = 4 + 4 + 8 + 4;

#[derive(Serialize)]
struct SaveV1Ref<'a> {
    saved_at_unix: u64,
    sim: &'a SimState,
}

#[derive(Deserialize)]
struct SaveV1 {
    saved_at_unix: u64,
    sim: SimState,
}

#[derive(Debug)]
pub struct Loaded {
    pub sim: SimState,
    pub saved_at_unix: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("i/o: {0}")]
    Io(#[from] io::Error),
    #[error("not a Terrarium save (bad magic)")]
    BadMagic,
    #[error("file truncated")]
    Truncated,
    #[error("checksum mismatch (expected {expected:08x}, got {actual:08x})")]
    Checksum { expected: u32, actual: u32 },
    #[error("save format v{0} is newer than this game (v{FORMAT_VERSION})")]
    TooNew(u32),
    #[error("save format v{0} is no longer supported")]
    Unsupported(u32),
    #[error("decode: {0}")]
    Decode(#[from] postcard::Error),
    #[error(transparent)]
    Invalid(#[from] WorldError),
}

pub fn encode(sim: &SimState, saved_at_unix: u64) -> Result<Vec<u8>, SaveError> {
    let body = postcard::to_stdvec(&SaveV1Ref { saved_at_unix, sim })?;
    let mut out = Vec::with_capacity(HEADER_LEN + body.len());
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&(body.len() as u64).to_le_bytes());
    out.extend_from_slice(&crc32fast::hash(&body).to_le_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode(bytes: &[u8]) -> Result<Loaded, SaveError> {
    if bytes.len() < HEADER_LEN {
        return Err(if bytes.starts_with(&MAGIC) || bytes.len() < 4 {
            SaveError::Truncated
        } else {
            SaveError::BadMagic
        });
    }
    if bytes[0..4] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    let le_u32 = |r: std::ops::Range<usize>| u32::from_le_bytes(bytes[r].try_into().unwrap());
    let version = le_u32(4..8);
    let body_len = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    let expected = le_u32(16..20);
    let body = &bytes[HEADER_LEN..];
    if body.len() as u64 != body_len {
        return Err(SaveError::Truncated);
    }
    let actual = crc32fast::hash(body);
    if actual != expected {
        return Err(SaveError::Checksum { expected, actual });
    }
    decode_body(version, body)
}

fn decode_body(version: u32, body: &[u8]) -> Result<Loaded, SaveError> {
    let mut loaded = match version {
        1 => {
            let s: SaveV1 = postcard::from_bytes(body)?;
            Loaded {
                sim: s.sim,
                saved_at_unix: s.saved_at_unix,
            }
        }
        v if v > FORMAT_VERSION => return Err(SaveError::TooNew(v)),
        v => return Err(SaveError::Unsupported(v)),
    };
    loaded.sim.validate()?;
    Ok(loaded)
}

pub fn backup_path(main: &Path) -> PathBuf {
    with_suffix(main, ".bak")
}

fn tmp_path(main: &Path) -> PathBuf {
    with_suffix(main, ".tmp")
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Crash-safe write: write and fsync a temp file, rotate the current save to
/// `.bak`, then rename the temp file into place. A crash at any point leaves
/// either the old save, or the backup plus a complete temp file.
pub fn write(path: &Path, sim: &SimState, saved_at_unix: u64) -> Result<(), SaveError> {
    let bytes = encode(sim, saved_at_unix)?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let tmp = tmp_path(path);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        fs::rename(path, backup_path(path))?;
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

fn read(path: &Path) -> Result<Loaded, SaveError> {
    decode(&fs::read(path)?)
}

#[derive(Debug)]
pub enum LoadOutcome {
    NoSave,
    Loaded(Loaded),
    /// The main save was unreadable; it was moved to `set_aside` and the
    /// backup was loaded instead.
    RecoveredFromBackup {
        loaded: Loaded,
        main_error: SaveError,
        set_aside: Option<PathBuf>,
    },
    /// Neither file was usable. Unreadable files were moved aside (never
    /// deleted) so a fresh world cannot overwrite them.
    Unrecoverable {
        main_error: SaveError,
        backup_error: SaveError,
        set_aside: Option<PathBuf>,
    },
}

/// Load the save at `path`, falling back to its `.bak`.
///
/// Side effect: an unreadable main file is renamed to
/// `<path>.unreadable-<unix>`. Otherwise the next autosave would rotate it over
/// the good backup. A save from a newer game version is set aside the same way,
/// so this build never overwrites it.
pub fn load_with_recovery(path: &Path, now_unix: u64) -> LoadOutcome {
    let backup = backup_path(path);
    let main_error = match read(path) {
        Ok(loaded) => return LoadOutcome::Loaded(loaded),
        Err(SaveError::Io(e)) if e.kind() == io::ErrorKind::NotFound && !backup.exists() => {
            return LoadOutcome::NoSave;
        }
        Err(e) => e,
    };

    let set_aside = path.exists().then(|| {
        let dest = with_suffix(path, &format!(".unreadable-{now_unix}"));
        fs::rename(path, &dest).ok().map(|_| dest)
    });
    let set_aside = set_aside.flatten();

    match read(&backup) {
        Ok(loaded) => LoadOutcome::RecoveredFromBackup {
            loaded,
            main_error,
            set_aside,
        },
        Err(backup_error) => {
            if backup.exists() {
                let dest = with_suffix(&backup, &format!(".unreadable-{now_unix}"));
                let _ = fs::rename(&backup, dest);
            }
            LoadOutcome::Unrecoverable {
                main_error,
                backup_error,
                set_aside,
            }
        }
    }
}
