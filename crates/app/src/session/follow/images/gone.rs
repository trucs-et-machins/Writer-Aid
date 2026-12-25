//! A purged picture follows a re-key as purged (ADR 0027): its gone marker is written into the
//! new folder without needing its blob, and over a live record there, as a removal wins in sync.

use std::path::Path;

use wa_domain::{AttachmentRecord, Id};
use wa_vault::{ObjectKind, Vault, VaultError, read_stored, write_new_object};

use super::{Carried, count, set_aside, wrote};
use crate::attachments::{purge, read_records};

/// Whether `plain` is a gone marker.
pub(super) fn is_marker(plain: &[u8]) -> bool {
    AttachmentRecord::read(plain).is_ok_and(|record| record.is_gone())
}

/// Whether the metadata of `id` in `vault` is a gone marker.
pub(super) fn removed_in(vault: &Vault, id: &[u8; 16]) -> bool {
    let object = Id::<()>::from_bytes(*id);
    matches!(
        read_stored(vault, ObjectKind::Attachment, &object),
        Ok(Some(plain)) if is_marker(&plain)
    )
}

/// Writes the gone marker `plain` of picture `id` into `new`. A live record there gives way; a
/// marker or a record of another state stays.
pub(super) fn place(
    (new, new_kept): (&Vault, &Path),
    id: &[u8; 16],
    plain: &[u8],
    carried: &mut Carried,
) {
    let kind = ObjectKind::Attachment;
    let object = Id::<()>::from_bytes(*id);
    let written = match read_stored(new, kind, &object) {
        Ok(None) => write_new_object(new, kind, &object, plain),
        Ok(Some(held)) => match AttachmentRecord::read(&held) {
            Ok(AttachmentRecord::Live(_)) => new.write(kind, &object, plain),
            _ => return count(&mut carried.present),
        },
        Err(VaultError::Damaged) if set_aside(new, new_kept, kind, id).is_ok() => {
            count(&mut carried.repaired);
            write_new_object(new, kind, &object, plain)
        },
        Err(err) => Err(err),
    };
    match written {
        Ok(()) => wrote(carried, kind, id),
        Err(_) => count(&mut carried.failed),
    }
}

/// Empties the blob of every picture `new` holds as removed, as an unlock does ([`purge::finish`]):
/// a marker carried over a live record leaves its bytes, and so may a blob carried after it.
pub(super) fn empty_removed(new: &Vault) {
    purge::finish(new, &read_records(new));
}

#[cfg(test)]
mod tests;
