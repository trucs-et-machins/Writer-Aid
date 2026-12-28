//! The files of the jar: `<id>.cut`, and `days.sealed` with its count of days. Links, folders
//! and other names are ignored.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use wa_domain::{Cut, CutDays, CutId};
use wa_vault::{Vault, fsx};
use zeroize::Zeroizing;

use crate::error::AppError;
use crate::paths::Paths;

const EXTENSION: &str = ".cut";
const DAYS: &str = "days.sealed";

/// What a file of the jar holds. The name keeps it apart from the other sealed secrets.
#[derive(Serialize, Deserialize)]
#[serde(tag = "what", content = "it", rename_all = "snake_case")]
enum Payload {
    Cut(Box<Cut>),
    CutDays(Box<CutDays>),
}

/// The jar's folder in `slot`.
pub(crate) fn folder(slot: &Paths) -> PathBuf {
    slot.local().join("cuts")
}

/// The jar's folder in one slot.
#[derive(Clone, Debug)]
pub(crate) struct Shelf {
    dir: PathBuf,
}

impl Shelf {
    /// The shelf of `slot`.
    pub(crate) fn of(slot: &Paths) -> Self {
        Self { dir: folder(slot) }
    }

    /// The shelf in the folder `dir`.
    pub(crate) const fn at(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The cut files, readable or not, sorted by id. A missing folder holds none.
    ///
    /// # Errors
    /// I/O errors other than a missing folder.
    pub(crate) fn files(&self) -> io::Result<Vec<(CutId, PathBuf)>> {
        let mut found: Vec<(CutId, PathBuf)> = entries(&self.dir)?
            .into_iter()
            .filter_map(|path| Some((id_of(&path)?, path)))
            .collect();
        found.sort_by_key(|(id, _path)| *id.as_bytes());
        Ok(found)
    }

    /// Where the cut `id` is kept.
    pub(crate) fn file(&self, id: CutId) -> PathBuf {
        self.dir.join(format!("{id}{EXTENSION}"))
    }

    /// Every cut that opens with `vault`, and how many files do not.
    pub(crate) fn read_all(&self, vault: Option<&Vault>) -> (Vec<Cut>, usize) {
        let files = self.files().unwrap_or_else(|err| {
            log::warn!("the kept cuts could not be listed: {err}");
            Vec::new()
        });
        let all = files.len();
        let read = |(id, _path): (CutId, PathBuf)| self.read(vault?, id);
        let cuts: Vec<Cut> = files.into_iter().filter_map(read).collect();
        let failed = all.saturating_sub(cuts.len());
        (cuts, failed)
    }

    /// The cut `id`; `None` if it is missing, damaged, of another key or of a newer version.
    pub(crate) fn read(&self, vault: &Vault, id: CutId) -> Option<Cut> {
        let plain = self.plain(vault, id).unwrap_or_else(|err| {
            log::warn!("a kept cut could not be read: {err}");
            None
        })?;
        cut_in(&plain).filter(|cut| cut.id == id)
    }

    /// What the file of cut `id` holds, whatever version wrote it; `None` if it is missing or
    /// does not open with `vault`.
    ///
    /// # Errors
    /// The disk's: the file may well be whole.
    pub(crate) fn plain(&self, vault: &Vault, id: CutId) -> io::Result<Option<Zeroizing<Vec<u8>>>> {
        let sealed = fsx::read_optional(&self.file(id))?;
        Ok(sealed.and_then(|bytes| vault.open(&bytes).ok()))
    }

    /// Seals and writes what [`Self::plain`] answered elsewhere, and reads it back.
    ///
    /// # Errors
    /// Sealing, writing or reading back failed, or the file does not hold it.
    pub(crate) fn put_plain(&self, vault: &Vault, id: CutId, plain: &[u8]) -> Result<(), AppError> {
        fsx::write_private(&self.file(id), &vault.seal(plain)?)?;
        let there = self.plain(vault, id)?;
        if there.is_some_and(|it| it.as_slice() == plain) {
            Ok(())
        } else {
            Err(AppError::Malformed)
        }
    }

    /// The count of days; `None` if it is missing or cannot be read.
    pub(crate) fn days(&self, vault: &Vault) -> Option<CutDays> {
        let sealed = fsx::read_optional(&self.dir.join(DAYS)).ok()??;
        match serde_json::from_slice(&vault.open(&sealed).ok()?).ok()? {
            Payload::CutDays(days) => Some(*days),
            Payload::Cut(_) => None,
        }
    }

    /// Seals and writes a cut, replacing its previous version.
    ///
    /// # Errors
    /// Sealing or writing failed; the previous version is untouched.
    pub(crate) fn write(&self, vault: &Vault, cut: &Cut) -> Result<(), AppError> {
        let payload = Payload::Cut(Box::new(cut.clone()));
        save(vault, &self.file(cut.id), &payload)
    }

    /// Seals and writes the count of days.
    ///
    /// # Errors
    /// As [`Self::write`].
    pub(crate) fn write_days(&self, vault: &Vault, days: &CutDays) -> Result<(), AppError> {
        let payload = Payload::CutDays(Box::new(days.clone()));
        save(vault, &self.dir.join(DAYS), &payload)
    }

    /// Deletes the cut `id`, if it is here.
    ///
    /// # Errors
    /// The disk's.
    pub(crate) fn remove(&self, id: CutId) -> io::Result<()> {
        fsx::remove_optional(&self.file(id))
    }

    /// Deletes every file but the count of days: cuts, and what a cut-off write left.
    ///
    /// # Errors
    /// The disk's, once every file was tried.
    pub(crate) fn clear(&self) -> io::Result<()> {
        let mut failed = Ok(());
        for path in entries(&self.dir)? {
            if path.file_name().is_some_and(|name| name != DAYS)
                && let Err(err) = fsx::remove_optional(&path)
            {
                failed = Err(err);
            }
        }
        failed
    }
}

/// The cut in the bytes of a file; `None` for anything else.
pub(crate) fn cut_in(plain: &[u8]) -> Option<Cut> {
    match serde_json::from_slice(plain).ok()? {
        Payload::Cut(cut) => Some(*cut),
        Payload::CutDays(_) => None,
    }
}

fn save(vault: &Vault, path: &Path, payload: &Payload) -> Result<(), AppError> {
    let json = bytes_of(payload)?;
    Ok(fsx::write_private(path, &vault.seal(&json)?)?)
}

/// The bytes of a file holding `cut`.
///
/// # Errors
/// It cannot be encoded.
pub(crate) fn plain_of(cut: Cut) -> Result<Zeroizing<Vec<u8>>, AppError> {
    bytes_of(&Payload::Cut(Box::new(cut)))
}

fn bytes_of(payload: &Payload) -> Result<Zeroizing<Vec<u8>>, AppError> {
    let json = serde_json::to_vec(payload).map_err(|_err| AppError::Malformed)?;
    Ok(Zeroizing::new(json))
}

/// The plain files in `dir`; none if it is missing.
fn entries(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let found = match fs::read_dir(dir) {
        Ok(found) => found,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    Ok(found
        .filter_map(Result::ok)
        .filter(|entry| entry.metadata().is_ok_and(|meta| meta.is_file()))
        .map(|entry| entry.path())
        .collect())
}

fn id_of(path: &Path) -> Option<CutId> {
    CutId::parse(path.file_name()?.to_str()?.strip_suffix(EXTENSION)?).ok()
}
