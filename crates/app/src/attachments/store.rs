//! Writes of image metadata: a live record once, then at most a gone marker, so a removal
//! always wins (ADR 0027). A file that does not read is never written over. Callers hold the
//! session lock from reading the records to writing them, so no other write comes between.

#![cfg_attr(
    not(test),
    expect(dead_code, reason = "the import (F4b) and the purge (F5) call these")
)]

use wa_domain::{Attachment, AttachmentRecord, AttachmentTombstone, Extra, Id, Timestamp};
use wa_vault::{ObjectKind, Vault, read_stored};

use super::records::Records;
use crate::error::AppError;

/// What is in the file of one picture now.
enum Current {
    /// No file.
    Absent,
    /// A live record.
    Live,
    /// A gone marker.
    Gone,
    /// A file that reads as nothing this version knows, or does not read.
    Kept,
}

/// Stores a live picture. Refused when its id already has a file of any kind.
pub(crate) fn put_live(
    vault: &Vault,
    records: &mut Records,
    picture: &Attachment,
) -> Result<(), AppError> {
    picture
        .check()
        .map_err(|err| AppError::invalid(&err.to_string()))?;
    let id = picture
        .id
        .ok_or_else(|| AppError::invalid("the picture has no id"))?;
    match current(vault, &id) {
        Current::Absent => write(
            vault,
            records,
            &id,
            &AttachmentRecord::Live(Box::new(picture.clone())),
        ),
        Current::Live | Current::Gone | Current::Kept => Err(AppError::invalid(
            "that picture is already stored, so it is kept as it is",
        )),
    }
}

/// Stores the gone marker of a picture, replacing a live record. A marker already there is
/// left as it is. A file that does not read is never written over.
pub(crate) fn put_gone(
    vault: &Vault,
    records: &mut Records,
    id: Id<()>,
    deleted: Timestamp,
) -> Result<(), AppError> {
    let marker = AttachmentTombstone {
        id: Some(id),
        deleted,
        extra: Extra::new(),
    };
    match current(vault, &id) {
        Current::Absent | Current::Live => write(
            vault,
            records,
            &id,
            &AttachmentRecord::Gone(Box::new(marker)),
        ),
        Current::Gone => Ok(()),
        Current::Kept => Err(AppError::invalid(
            "that file is kept as it is, so nothing was removed",
        )),
    }
}

/// What the file of `id` holds on disk now.
fn current(vault: &Vault, id: &Id<()>) -> Current {
    let Ok(stored) = read_stored(vault, ObjectKind::Attachment, id) else {
        return Current::Kept;
    };
    match stored {
        None => Current::Absent,
        Some(plain) => match AttachmentRecord::read(&plain) {
            Ok(AttachmentRecord::Live(_)) => Current::Live,
            Ok(AttachmentRecord::Gone(_)) => Current::Gone,
            Ok(AttachmentRecord::Other(_)) | Err(_) => Current::Kept,
        },
    }
}

/// Writes `record` as the file of `id` and holds it in memory.
fn write(
    vault: &Vault,
    records: &mut Records,
    id: &Id<()>,
    record: &AttachmentRecord,
) -> Result<(), AppError> {
    let bytes = record
        .write()
        .map_err(|err| AppError::invalid(&err.to_string()))?;
    vault.write(ObjectKind::Attachment, id, &bytes)?;
    records.hold(*id.as_bytes(), record.clone());
    Ok(())
}
