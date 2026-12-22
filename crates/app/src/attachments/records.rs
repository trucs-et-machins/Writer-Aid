//! The metadata records of the open vault, read at unlock. Only `attachments/` is read: a
//! blob is never opened here, and the records live in memory until the vault locks.

use std::collections::{BTreeMap, BTreeSet};

use wa_domain::{AttachmentRecord, Id};
use wa_vault::{ObjectKind, Vault, VaultError, read_stored, stored_ids};
use zeroize::Zeroizing;

use crate::error::AppError;

/// The metadata records of the open vault, by raw id, and the files that did not read.
#[derive(Default)]
pub(crate) struct Records {
    /// Records that read, by the id of their file.
    found: BTreeMap<[u8; 16], AttachmentRecord>,
    /// Files that could not be read or are not a picture record. They are never written over.
    unreadable: BTreeSet<[u8; 16]>,
}

impl Records {
    /// The record of picture `id`, if one reads.
    pub(crate) fn get(&self, id: &[u8; 16]) -> Option<&AttachmentRecord> {
        self.found.get(id)
    }

    /// How many records read.
    pub(crate) fn len(&self) -> usize {
        self.found.len()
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
}

/// Reads every metadata record of `vault`. Blobs are not touched.
pub(crate) fn read_records(vault: &Vault) -> Result<Records, AppError> {
    let ids = stored_ids(vault, ObjectKind::Attachment)?;
    Ok(read_with(&ids, |kind, id| {
        read_stored(vault, kind, &Id::<()>::from_bytes(*id))
    }))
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
