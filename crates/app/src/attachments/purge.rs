//! Purging a picture (ADR 0027): its gone marker is written first, then its blob is emptied.
//! Only the marker means "deleted", so a blob without one is never taken as removed. A crash
//! between the two steps is finished at the next unlock by [`finish`]. Whether a picture is
//! still used is the caller's question (ADR 0029).

use wa_domain::{AttachmentRecord, Id, Timestamp};
use wa_vault::{ObjectKind, Vault, empty_blob, read_stored};

use super::records::Records;
use super::store::put_gone;
use crate::error::AppError;

/// Purges picture `id`: its marker, then its blob emptied. Only a picture whose live record
/// this vault holds is purged; a picture with no record here, or one this build cannot read,
/// is left alone, since a record that arrives later must not be removed unseen.
///
/// `written` counts the files written, also when a later step fails.
///
/// # Errors
/// The marker's refusals ([`put_gone`]) and I/O failures. Repeating the call finishes it.
pub(crate) fn purge(
    vault: &Vault,
    records: &mut Records,
    id: [u8; 16],
    now: Timestamp,
    written: &mut u32,
) -> Result<(), AppError> {
    let live = matches!(records.get(&id), Some(AttachmentRecord::Live(_)));
    let gone = matches!(records.get(&id), Some(AttachmentRecord::Gone(_)));
    if live {
        put_gone(vault, records, Id::from_bytes(id), now)?;
        *written += 1;
    } else if !gone {
        return Ok(());
    }
    if holds_bytes(vault, id) {
        empty_blob(vault, &Id::from_bytes(id))?;
        *written += 1;
    }
    Ok(())
}

/// Empties the blob of every picture whose marker exists and whose blob still holds bytes:
/// what a crash between the two steps of [`purge`] leaves, or a removal that synced in.
/// Blobs are read only for those markers. Returns how many blobs were emptied; a failure is
/// logged and the next unlock tries again.
pub(crate) fn finish(vault: &Vault, records: &Records) -> u32 {
    let mut emptied = 0;
    for (id, _) in records.iter().filter(|(_, record)| is_gone(record)) {
        if !holds_bytes(vault, *id) {
            continue;
        }
        match empty_blob(vault, &Id::from_bytes(*id)) {
            Ok(()) => emptied += 1,
            Err(err) => log::warn!("a purged picture's blob could not be emptied: {err}"),
        }
    }
    emptied
}

/// Whether blob `id` has a file that is not already emptied, one that does not read included.
fn holds_bytes(vault: &Vault, id: [u8; 16]) -> bool {
    match read_stored(vault, ObjectKind::Blob, &Id::<()>::from_bytes(id)) {
        Ok(found) => found.is_some_and(|plain| !plain.is_empty()),
        Err(_damaged) => true,
    }
}

/// Whether a record is a gone marker.
const fn is_gone(record: &AttachmentRecord) -> bool {
    matches!(record, AttachmentRecord::Gone(_))
}
