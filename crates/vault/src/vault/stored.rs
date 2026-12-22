//! Reading objects that already sit in a vault folder, for the carry of images after a
//! re-key (ADR 0027). The size is checked before the file is read.

use wa_domain::Id;
use zeroize::Zeroizing;

use super::Vault;
use super::peek::open_object;
use crate::envelope::{ObjectKind, size};
use crate::error::VaultError;
use crate::layout;

/// Decrypts the object `id` of `kind` stored in the folder of `vault`: `None` if no file
/// of that name exists. A file longer than the largest envelope of its kind is refused
/// before it is read.
///
/// # Errors
/// [`VaultError::Damaged`] if the file is too long, or it cannot be opened as that object
/// of that vault; [`VaultError::Io`] for other read errors.
pub fn read_stored<K>(
    vault: &Vault,
    kind: ObjectKind,
    id: &Id<K>,
) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
    let path = layout::object_path(&vault.dir, kind, id.as_bytes())?;
    read_kept(vault, kind, id, &path)
}

/// Decrypts the file at `path` as the object `id` of `kind` in `vault`, with the same size
/// check as [`read_stored`]; `None` if there is no file.
///
/// # Errors
/// As [`read_stored`].
pub fn read_kept<K>(
    vault: &Vault,
    kind: ObjectKind,
    id: &Id<K>,
    path: &std::path::Path,
) -> Result<Option<Zeroizing<Vec<u8>>>, VaultError> {
    let Some(sealed) = layout::read_object(path, size::envelope_max(kind))? else {
        return Ok(None);
    };
    open_object(vault, kind, id, &sealed).map(Some)
}

/// The ids of the object files of `kind` in the folder of `vault`, sorted.
///
/// # Errors
/// [`VaultError::NotStored`] for [`ObjectKind::Secret`]; I/O errors listing the folder.
pub fn stored_ids(vault: &Vault, kind: ObjectKind) -> Result<Vec<[u8; 16]>, VaultError> {
    layout::list(&vault.dir, kind)
}

/// Whether the folder of `vault` holds a file for the object `id` of `kind`.
///
/// # Errors
/// [`VaultError::NotStored`] for [`ObjectKind::Secret`].
pub fn has_stored(vault: &Vault, kind: ObjectKind, id: &[u8; 16]) -> Result<bool, VaultError> {
    Ok(layout::object_path(&vault.dir, kind, id)?.is_file())
}
