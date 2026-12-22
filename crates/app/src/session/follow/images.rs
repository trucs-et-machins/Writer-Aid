//! Images follow a re-key (ADR 0027): what this device holds under the old key and the new
//! generation lacks is sealed again under the new key, into the new vault folder.
//!
//! Nothing is removed here: the old copy stays until remove-old, which refuses while an
//! image is missing elsewhere. Each file is read on its own, after its size is checked, and
//! written with `write_new_object`, so a file already there is never replaced. A crash
//! leaves at most whole files behind, and repeating the carry adds only what is still
//! missing. Kinds come as a parameter: the sync set does not hold them yet.

use wa_domain::Id;
use wa_vault::{
    ObjectKind, Vault, VaultError, has_stored, read_stored, stored_ids, write_new_object,
};

use crate::error::AppError;

/// The kinds of an image: its metadata and its bytes.
pub(crate) const IMAGE_KINDS: [ObjectKind; 2] = [ObjectKind::Attachment, ObjectKind::Blob];

/// What one carry did, counted over every file it looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Carried {
    /// Files newly written into the new folder.
    pub(crate) written: u32,
    /// Files the new folder already had, left as they are.
    pub(crate) present: u32,
    /// Files that could not be opened as their object; they stay where they are.
    pub(crate) unreadable: u32,
}

/// Seals again every object of `kinds` that `old` holds and `new` lacks, into `new`.
///
/// # Errors
/// Any I/O error writing into `new`; the caller then keeps the old generation in use, so
/// the carry is retried on the next unlock.
pub(crate) fn carry(old: &Vault, new: &Vault, kinds: &[ObjectKind]) -> Result<Carried, AppError> {
    let mut carried = Carried::default();
    for &kind in kinds {
        for id in stored_ids(old, kind)? {
            carry_one(old, new, kind, &id, &mut carried)?;
        }
    }
    Ok(carried)
}

/// Carries one object: skipped when `new` has it, counted when it cannot be opened.
fn carry_one(
    old: &Vault,
    new: &Vault,
    kind: ObjectKind,
    id: &[u8; 16],
    carried: &mut Carried,
) -> Result<(), AppError> {
    if has_stored(new, kind, id)? {
        carried.present = carried.present.saturating_add(1);
        return Ok(());
    }
    let object = Id::<()>::from_bytes(*id);
    let plain = match read_stored(old, kind, &object) {
        Ok(Some(plain)) => plain,
        Ok(None) => return Ok(()),
        Err(VaultError::Damaged) => {
            carried.unreadable = carried.unreadable.saturating_add(1);
            return Ok(());
        },
        Err(err) => return Err(err.into()),
    };
    match write_new_object(new, kind, &object, &plain) {
        Ok(()) => carried.written = carried.written.saturating_add(1),
        Err(VaultError::AlreadyExists) => carried.present = carried.present.saturating_add(1),
        Err(err) => return Err(err.into()),
    }
    Ok(())
}

#[cfg(test)]
#[path = "images/tests.rs"]
mod tests;
