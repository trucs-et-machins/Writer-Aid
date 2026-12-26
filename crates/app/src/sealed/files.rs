//! The files of the sealed inbox: the public key file, and one file per waiting capture
//! under `local/inbox/` (ADR 0030). Only names of the form `<id>.was` count; links,
//! folders and anything else in the folder are ignored.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use wa_domain::PageId;
use wa_vault::{INBOX_SEALED_MAX, InboxKey, Vault, fsx};

use crate::error::AppError;
use crate::paths::Paths;

/// The extension of a sealed capture file.
const EXTENSION: &str = ".was";

/// One waiting capture: its file and the id it was sealed as.
pub(crate) struct Waiting {
    /// The capture's file.
    pub(crate) path: PathBuf,
    /// The page id the capture is filed under.
    pub(crate) id: PageId,
}

/// The public key of the slot in use, if it is usable: readable, made for the vault in that
/// slot, and able to seal (a trial seal of nothing). Anything else is no key at all.
pub(crate) fn read_key(paths: &Paths) -> Option<InboxKey> {
    let bytes = match fsx::read_optional(&paths.inbox_key()) {
        Ok(bytes) => bytes?,
        Err(err) => {
            log::warn!("the inbox key could not be read: {err}");
            return None;
        },
    };
    let key = InboxKey::from_bytes(&bytes).ok()?;
    let header = Vault::read_header(&paths.vault()).ok()?;
    if !key.is_for(&header) {
        log::warn!("the inbox key belongs to another vault: captures wait for an unlock");
        return None;
    }
    if key.seal(&PageId::random().ok()?, &[]).is_err() {
        log::warn!("the inbox key cannot seal: captures wait for an unlock");
        return None;
    }
    Some(key)
}

/// Writes the public key of `vault` for the slot in use, only when missing or different.
///
/// # Errors
/// The key cannot be derived, or the file cannot be read or written.
pub(crate) fn refresh_key(paths: &Paths, vault: &Vault) -> Result<(), AppError> {
    let bytes = InboxKey::of(vault)?.to_bytes();
    if fsx::read_optional(&paths.inbox_key())?.as_deref() == Some(bytes.as_slice()) {
        return Ok(());
    }
    fsx::write_private(&paths.inbox_key(), &bytes)?;
    Ok(())
}

/// [`refresh_key`] with a failure logged: the unlock goes on, the next one writes it again.
pub(crate) fn refresh_key_logged(paths: &Paths, vault: &Vault) {
    if let Err(err) = refresh_key(paths, vault) {
        log::warn!("the inbox key could not be written: {err}");
    }
}

/// The captures waiting in `dir`, sorted by id. A missing folder holds none.
///
/// # Errors
/// I/O errors other than a missing folder.
pub(crate) fn captures(dir: &Path) -> io::Result<Vec<Waiting>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut found: Vec<Waiting> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|kind| !kind.is_dir() && !kind.is_symlink())
        })
        .filter_map(|entry| {
            let name = entry.file_name();
            let id = id_of(name.to_str()?)?;
            Some(Waiting {
                path: entry.path(),
                id,
            })
        })
        .collect();
    found.sort_by_key(|waiting| waiting.id.to_string());
    Ok(found)
}

/// The capture id a file name names: `<id>.was`, nothing else.
fn id_of(name: &str) -> Option<PageId> {
    PageId::parse(name.strip_suffix(EXTENSION)?).ok()
}

/// The file name of capture `id`.
pub(crate) fn name_of(id: &PageId) -> String {
    format!("{id}{EXTENSION}")
}

/// Reads a capture file, refusing one above [`INBOX_SEALED_MAX`] before reading it.
///
/// # Errors
/// Too large, or any I/O error.
pub(crate) fn read_capture(path: &Path) -> io::Result<Vec<u8>> {
    let limit = u64::try_from(INBOX_SEALED_MAX).unwrap_or(u64::MAX);
    let file = File::open(path)?;
    if file.metadata()?.len() > limit {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1)).read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(bytes)
}

/// Writes a new capture file; it never replaces one.
///
/// # Errors
/// `AlreadyExists` or any I/O error.
pub(crate) fn write_new(dir: &Path, id: &PageId, sealed: &[u8]) -> io::Result<()> {
    fsx::write_new(&dir.join(name_of(id)), sealed)
}

/// Moves the capture file `path`, which does not open, into `dir` unchanged; it never
/// replaces one there.
///
/// # Errors
/// `AlreadyExists` or any I/O error.
pub(crate) fn set_aside(path: &Path, dir: &Path, id: &PageId) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let to = dir.join(name_of(id));
    if to.symlink_metadata().is_ok() {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    fs::rename(path, to)
}
