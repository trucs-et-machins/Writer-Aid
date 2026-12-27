//! The picture records of the open vault: read at unlock, brought up to date when sync installs
//! a file, and dropped with the vault at lock. Blobs are never opened here.

#[cfg(test)]
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use wa_domain::{AttachmentRecord, BlobFile, Id, ImageId, PictureState, picture_state};
use wa_vault::{ObjectKind, Vault, VaultError, read_stored, stored_ids};
use wa_workspace::PictureFact;
use zeroize::Zeroizing;

#[cfg(test)]
thread_local! {
    /// Picture checks made on this thread, for the tests that count them.
    pub(crate) static CHECKS: Cell<usize> = const { Cell::new(0) };
}

/// The picture records of the open vault, by raw id, and the files that did not read.
pub(crate) struct Records {
    /// Records that read, by the id of their file.
    found: BTreeMap<[u8; 16], AttachmentRecord>,
    /// Files that could not be read or are not a picture record. They are never written over.
    unreadable: BTreeSet<[u8; 16]>,
    /// Whether the picture folder could be listed. When it could not, nothing is held and no
    /// picture reads as removed: every picture counts as not read.
    listed: bool,
    /// Pictures whose blob failed to read or to match its record, until a new blob arrives.
    damaged: BTreeSet<[u8; 16]>,
}

impl Default for Records {
    fn default() -> Self {
        Self {
            found: BTreeMap::new(),
            unreadable: BTreeSet::new(),
            listed: true,
            damaged: BTreeSet::new(),
        }
    }
}

impl Records {
    /// The record of picture `id`, if one reads.
    pub(crate) fn get(&self, id: &[u8; 16]) -> Option<&AttachmentRecord> {
        self.found.get(id)
    }

    /// Every record that reads, by raw id.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&[u8; 16], &AttachmentRecord)> {
        self.found.iter()
    }

    /// Whether the picture folder could be listed when these were read.
    pub(crate) const fn listed(&self) -> bool {
        self.listed
    }

    /// How many records read.
    pub(crate) fn len(&self) -> usize {
        self.found.len()
    }

    /// Whether a live picture record is held.
    pub(crate) fn has_live(&self) -> bool {
        self.found
            .values()
            .any(|record| matches!(record, AttachmentRecord::Live(_)))
    }

    /// How many files did not read.
    pub(crate) fn unreadable_count(&self) -> usize {
        self.unreadable.len()
    }

    /// Holds `record` for picture `id`, as the store just wrote it.
    pub(crate) fn hold(&mut self, id: [u8; 16], record: AttachmentRecord) {
        self.unreadable.remove(&id);
        self.found.insert(id, record);
    }

    /// Reads the file of picture `id` again and holds what it says now. Returns false when the
    /// file does not read; a file that is gone reads as nothing held.
    pub(crate) fn refresh(&mut self, vault: &Vault, id: [u8; 16]) -> bool {
        self.forget(id);
        let one = read_with(&[id], |kind, object| {
            read_stored(vault, kind, &Id::<()>::from_bytes(*object))
        });
        let readable = one.unreadable.is_empty();
        self.found.extend(one.found);
        self.unreadable.extend(one.unreadable);
        readable
    }

    /// Drops what is held for picture `id`. The file is not touched.
    pub(crate) fn forget(&mut self, id: [u8; 16]) {
        self.found.remove(&id);
        self.unreadable.remove(&id);
    }

    /// Remembers that the blob of picture `id` did not read or did not match its record.
    pub(crate) fn mark_damaged(&mut self, id: [u8; 16]) {
        self.damaged.insert(id);
    }

    /// Keeps the damage held by `old`, except for the ids of `rewritten`, whose blob was written.
    pub(crate) fn keep_damage(&mut self, old: &Self, rewritten: &BTreeSet<[u8; 16]>) {
        self.damaged = old.damaged.difference(rewritten).copied().collect();
    }

    /// Forgets the damage of picture `id`, as a new blob for it arrived.
    pub(crate) fn clear_damaged(&mut self, id: [u8; 16]) {
        self.damaged.remove(&id);
    }

    /// Whether picture `id` is known to be damaged.
    pub(crate) fn is_damaged(&self, id: &[u8; 16]) -> bool {
        self.damaged.contains(id)
    }
}

/// Reads every metadata record of `vault`. Blobs are not touched. A folder that cannot be
/// listed is logged without names and leaves nothing held, marked as not listed; the unlock
/// goes on.
pub(crate) fn read_records(vault: &Vault) -> Records {
    let listed = match stored_ids(vault, ObjectKind::Attachment) {
        Ok(ids) if folder_is_folder(&vault.dir().join("attachments")) => {
            return read_with(&ids, |kind, id| {
                read_stored(vault, kind, &Id::<()>::from_bytes(*id))
            });
        },
        _ => false,
    };
    log::warn!("the picture folder could not be listed; its pictures count as not read");
    Records {
        listed,
        ..Records::default()
    }
}

/// Whether the picture folder is a folder or absent. A file in its place is not listed, on
/// every system, whatever the listing says.
fn folder_is_folder(folder: &Path) -> bool {
    match fs::metadata(folder) {
        Ok(meta) => meta.is_dir(),
        Err(err) => err.kind() == io::ErrorKind::NotFound,
    }
}

/// Reads the files of `ids` through `read`. Every request is for the attachment folder.
pub(crate) fn read_with(
    ids: &[[u8; 16]],
    mut read: impl FnMut(ObjectKind, &[u8; 16]) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError>,
) -> Records {
    let mut records = Records::default();
    for id in ids {
        match read(ObjectKind::Attachment, id) {
            Ok(Some(plain)) => match AttachmentRecord::read(&plain) {
                Ok(record) => records.hold(*id, record),
                Err(_err) => {
                    records.unreadable.insert(*id);
                },
            },
            Ok(None) => {},
            Err(_) => {
                records.unreadable.insert(*id);
            },
        }
    }
    records
}

/// Where picture `id` stands. Only the blob's file name is checked; the blob is opened only by
/// the read that marks it `Damaged` (see [`Records::mark_damaged`]). The mark counts only
/// while the file is there: without it the picture is not here yet.
pub(crate) fn picture_of(vault: &Vault, records: &Records, id: &[u8; 16]) -> PictureState {
    #[cfg(test)]
    CHECKS.with(|checks| checks.set(checks.get() + 1));
    if !records.listed() {
        return PictureState::NotYet;
    }
    let blob = if !vault.holds_file(ObjectKind::Blob, &Id::<()>::from_bytes(*id)) {
        BlobFile::Absent
    } else if records.is_damaged(id) {
        BlobFile::Damaged
    } else {
        BlobFile::Present
    };
    picture_state(records.get(id), blob)
}

/// What the workspace needs of each picture on record: its state and size. Reads the records
/// and checks blob file names only; no blob is opened.
pub(crate) fn facts(vault: &Vault, records: &Records) -> Vec<(ImageId, PictureFact)> {
    records
        .iter()
        .filter_map(|(id, _)| {
            fact_of(vault, records, id).map(|fact| (Id::<()>::from_bytes(*id), fact))
        })
        .collect()
}

/// The fact of one picture on record, or none when no record of it reads.
pub(crate) fn fact_of(vault: &Vault, records: &Records, id: &[u8; 16]) -> Option<PictureFact> {
    let record = records.get(id)?;
    let (width, height) = match record {
        AttachmentRecord::Live(picture) => (picture.width, picture.height),
        AttachmentRecord::Gone(_) | AttachmentRecord::Other(_) => (0, 0),
    };
    Some(PictureFact {
        state: wire(picture_of(vault, records, id)),
        width,
        height,
    })
}

/// The state of a picture as the workspace and the UI name it.
const fn wire(state: PictureState) -> wa_api::PictureState {
    match state {
        PictureState::Here => wa_api::PictureState::Here,
        PictureState::NotYet => wa_api::PictureState::NotYet,
        PictureState::Removed => wa_api::PictureState::Removed,
        PictureState::Damaged => wa_api::PictureState::Damaged,
    }
}
