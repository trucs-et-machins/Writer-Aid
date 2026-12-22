//! Images follow a re-key (ADR 0027): what an older generation holds and the new one does
//! not open is sealed again under the new key, into the new vault folder.
//!
//! It runs from the stale-note import after a round, never from the unlock. Blobs go
//! before their metadata, so a crash between the two leaves a readable state. Each file is
//! read on its own after its size is checked. A file already in the new folder that opens
//! is left alone; one that does not open is set aside under `kept/` first, and the good
//! copy is written. Nothing is removed from an older folder. Every failure is counted, and
//! a counted file stays for the next start: nothing here returns an error.
//! PR 9 must connect the picture states (`picture.state`) to these counts.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_domain::Id;
use wa_vault::{
    ObjectKind, Vault, VaultError, read_kept, read_stored, stored_ids, write_new_object,
};

/// The kinds of an image, in the order they are carried: bytes first, then metadata.
pub(crate) const IMAGE_KINDS: [ObjectKind; 2] = [ObjectKind::Blob, ObjectKind::Attachment];

/// What a carry did, counted over every file it looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Carried {
    /// Files newly written into the new folder.
    pub(crate) written: u32,
    /// Files the new folder already holds, opened and left alone.
    pub(crate) present: u32,
    /// Damaged copies set aside under `kept/` before the good one was written.
    pub(crate) repaired: u32,
    /// Files that cannot be opened as their object; they stay and are retried.
    pub(crate) unreadable: u32,
    /// Reads or writes that failed; they stay and are retried.
    pub(crate) failed: u32,
}

impl Carried {
    /// Files still to bring across at a later start.
    pub(crate) const fn pending(self) -> u32 {
        self.unreadable.saturating_add(self.failed)
    }

    /// Adds `other`'s counts to these.
    pub(crate) const fn add(&mut self, other: Self) {
        self.written = self.written.saturating_add(other.written);
        self.present = self.present.saturating_add(other.present);
        self.repaired = self.repaired.saturating_add(other.repaired);
        self.unreadable = self.unreadable.saturating_add(other.unreadable);
        self.failed = self.failed.saturating_add(other.failed);
    }
}

/// Seals again every object of `kinds` that `old` holds and `new` does not open, and every
/// image set aside in `old_kept` (a race that was lost, ADR 0026). `new_kept` receives
/// damaged copies set aside.
pub(crate) fn carry(
    old: &Vault,
    new: &Vault,
    (old_kept, new_kept): (&Path, &Path),
    kinds: &[ObjectKind],
) -> Carried {
    let mut carried = Carried::default();
    for &kind in kinds {
        match stored_ids(old, kind) {
            Ok(ids) => ids
                .iter()
                .filter(|id| !(kind == ObjectKind::Blob && removed_here(old, id)))
                .for_each(|id| carry_one((old, new, new_kept), kind, id, &mut carried)),
            Err(_) => carried.failed = carried.failed.saturating_add(1),
        }
    }
    for (kind, id, file) in set_aside_images(old_kept) {
        carry_file((old, new), kind, &id, &file, &mut carried);
    }
    carried
}

/// Whether the old metadata of `id` is a gone marker: its blob is not carried (ADR 0027).
fn removed_here(old: &Vault, id: &[u8; 16]) -> bool {
    let object = Id::<()>::from_bytes(*id);
    let Ok(Some(plain)) = read_stored(old, ObjectKind::Attachment, &object) else {
        return false;
    };
    serde_json::from_slice::<serde_json::Value>(&plain)
        .is_ok_and(|json| json.get("state").and_then(serde_json::Value::as_str) == Some("gone"))
}

/// Seals the images of a generation that lost a race (ADR 0026) under `older`, into `kept`
/// as `<folder>-<id>-lost.wa`, so the winner carries them like its other set-aside versions.
/// Returns how many could not be sealed; those stay in the losing folder.
pub(crate) fn stash(ours: &Vault, older: &Vault, kept: &Path) -> u32 {
    let mut failed = 0_u32;
    for kind in IMAGE_KINDS {
        let Ok(ids) = stored_ids(ours, kind) else {
            count(&mut failed);
            continue;
        };
        for id in ids {
            if stash_one(ours, older, kept, kind, &id).is_err() {
                count(&mut failed);
            }
        }
    }
    failed
}

/// Seals one image of a losing generation under `older` into `kept`.
fn stash_one(
    ours: &Vault,
    older: &Vault,
    kept: &Path,
    kind: ObjectKind,
    id: &[u8; 16],
) -> Result<(), VaultError> {
    let object = Id::<()>::from_bytes(*id);
    let Some(plain) = read_stored(ours, kind, &object)? else {
        return Ok(());
    };
    let sealed = wa_vault::seal_object(older, kind, &object, &plain)?;
    let folder = kind.folder().unwrap_or_default();
    let name = kept.join(format!("{folder}-{object}-lost.wa"));
    fs::create_dir_all(kept).map_err(VaultError::from)?;
    wa_vault::fsx::write_atomic(&name, &sealed).map_err(VaultError::from)
}

/// Carries one object of the old folder.
fn carry_one(
    (old, new, new_kept): (&Vault, &Vault, &Path),
    kind: ObjectKind,
    id: &[u8; 16],
    carried: &mut Carried,
) {
    let object = Id::<()>::from_bytes(*id);
    let here = read_stored(new, kind, &object);
    if matches!(here, Ok(Some(_))) {
        carried.present = carried.present.saturating_add(1);
        return;
    }
    if kind == ObjectKind::Attachment && !blob_across(old, new, &object, carried) {
        return;
    }
    let plain = match read_stored(old, kind, &object) {
        Ok(Some(plain)) => plain,
        Ok(None) => return,
        Err(VaultError::Damaged) => return count(&mut carried.unreadable),
        Err(_) => return count(&mut carried.failed),
    };
    match here {
        Err(VaultError::Damaged) => match set_aside(new, new_kept, kind, id) {
            Ok(()) => count(&mut carried.repaired),
            Err(_) => return count(&mut carried.failed),
        },
        Err(_) => return count(&mut carried.failed),
        Ok(_) => {},
    }
    match write_new_object(new, kind, &object, &plain) {
        Ok(()) => count(&mut carried.written),
        Err(VaultError::AlreadyExists) => count(&mut carried.present),
        Err(_) => count(&mut carried.failed),
    }
}

/// Whether an image's bytes are in the new folder, so its metadata may follow. Metadata
/// whose bytes are absent in the old folder too is not an image and is left alone.
fn blob_across(old: &Vault, new: &Vault, object: &Id<()>, carried: &mut Carried) -> bool {
    match read_stored(new, ObjectKind::Blob, object) {
        Ok(Some(_)) => true,
        Ok(None) if matches!(read_stored(old, ObjectKind::Blob, object), Ok(None)) => false,
        _ => {
            count(&mut carried.failed);
            false
        },
    }
}

/// Carries one image file set aside in an older `kept/`.
fn carry_file(
    (old, new): (&Vault, &Vault),
    kind: ObjectKind,
    id: &[u8; 16],
    file: &Path,
    carried: &mut Carried,
) {
    let object = Id::<()>::from_bytes(*id);
    if matches!(read_stored(new, kind, &object), Ok(Some(_))) {
        return count(&mut carried.present);
    }
    let plain = match read_kept(old, kind, &object, file) {
        Ok(Some(plain)) => plain,
        Ok(None) => return,
        Err(VaultError::Damaged) => return count(&mut carried.unreadable),
        Err(_) => return count(&mut carried.failed),
    };
    match write_new_object(new, kind, &object, &plain) {
        Ok(()) => count(&mut carried.written),
        Err(VaultError::AlreadyExists) => count(&mut carried.present),
        Err(_) => count(&mut carried.failed),
    }
}

/// Moves a damaged copy of `id` out of the new folder into `kept/`, under the first free
/// `<folder>-<id>-damaged[-n].wa`; never over a file there.
fn set_aside(new: &Vault, kept: &Path, kind: ObjectKind, id: &[u8; 16]) -> io::Result<()> {
    let folder = kind.folder().unwrap_or_default();
    let object = Id::<()>::from_bytes(*id);
    let from = new.dir().join(folder).join(format!("{object}.wa"));
    let to = crate::paths::free_damaged_name(kept, kind, id)?;
    fs::rename(from, to)
}

/// The image files set aside in `kept/`: their kind, raw id and path.
fn set_aside_images(kept: &Path) -> Vec<(ObjectKind, [u8; 16], PathBuf)> {
    let Ok(entries) = fs::read_dir(kept) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let (kind, id) = image_of_name(path.file_name()?.to_str()?)?;
            Some((kind, id, path))
        })
        .collect()
}

/// The kind and raw id of a set-aside image file, `<folder>-<id>-<tag>.wa`.
pub(crate) fn image_of_name(name: &str) -> Option<(ObjectKind, [u8; 16])> {
    let mut parts = name.strip_suffix(".wa")?.splitn(3, '-');
    let kind = match parts.next()? {
        "attachments" => ObjectKind::Attachment,
        "blobs" => ObjectKind::Blob,
        _ => return None,
    };
    let id = Id::<()>::parse(parts.next()?).ok()?;
    Some((kind, *id.as_bytes()))
}

/// Whether a file of `kept/` is an image set aside (not a version of a page).
pub(crate) fn is_image_file(name: &str) -> bool {
    image_of_name(name).is_some()
}

const fn count(counter: &mut u32) {
    *counter = counter.saturating_add(1);
}

#[cfg(test)]
#[path = "images/tests.rs"]
mod tests;
