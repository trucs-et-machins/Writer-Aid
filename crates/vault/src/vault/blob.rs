//! Write-once objects, such as image blobs (ADR 0027): a file that exists is never replaced.

use std::io;

use wa_domain::Id;

use super::Vault;
use crate::envelope::{self, ObjectKind, size};
use crate::error::VaultError;
use crate::{fsx, layout};

/// Refuses a write to an older key generation, and a replacing write to a write-once kind.
pub(crate) const fn writable(vault: &Vault, kind: ObjectKind) -> Result<(), VaultError> {
    if vault.retired {
        return Err(VaultError::Retired);
    }
    if size::write_once(kind) {
        return Err(VaultError::WriteOnce);
    }
    Ok(())
}

/// Encrypts `data` into the object file of `id`, only if no file of that name exists.
///
/// Of several callers, in any process, exactly one succeeds; a file already there is
/// never overwritten.
///
/// # Errors
/// [`VaultError::AlreadyExists`] if the object is already stored; [`VaultError::TooLarge`]
/// above the kind's content limit, before anything is written; [`VaultError::NotStored`]
/// for [`ObjectKind::Secret`]; I/O errors.
pub fn write_new_object<K>(
    vault: &Vault,
    kind: ObjectKind,
    id: &Id<K>,
    data: &[u8],
) -> Result<(), VaultError> {
    if vault.retired {
        return Err(VaultError::Retired);
    }
    let path = layout::object_path(&vault.dir, kind, id.as_bytes())?;
    let sealed = envelope::seal(&vault.objects, &vault.address(kind, id.as_bytes()), data)?;
    match fsx::write_new(&path, &sealed) {
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Err(VaultError::AlreadyExists),
        other => other.map_err(VaultError::from),
    }
}

#[cfg(test)]
mod tests;
