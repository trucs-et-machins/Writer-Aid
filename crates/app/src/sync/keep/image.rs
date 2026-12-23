//! Images (ADR 0027) as the sync asks about them. A downloaded blob must open as its own
//! object before it is installed. Two copies of one image, after a re-key carried it by two
//! devices, are the same image. Attachment metadata is the same when its contents are.

use std::fs;
use std::path::Path;

use wa_domain::{AttachmentRecord, Id};
use wa_sync::{Content, SyncError};
use wa_vault::{ObjectKind, Vault, fsx};

use crate::error::AppError;
use crate::load::Object;
use crate::paths::Paths;
use crate::sync::peek;

/// Checks a blob downloaded as `path` before it is installed: it must open as the blob
/// `object` of `vault`. A damaged one is a failure of that file; one met without a key
/// waits for an unlock. An emptied one (a removal) waits until this vault holds the picture's
/// gone marker, so that a live picture never turns into an emptied file under its record.
pub(crate) fn check(
    vault: &Vault,
    object: Object,
    path: &str,
    theirs: &[u8],
) -> Result<(), SyncError> {
    match peek::open_theirs(vault, object, theirs) {
        Ok(Some(plain)) if plain.is_empty() && !record_gone(vault, object) => {
            Err(SyncError::Conflict(path.to_owned()))
        },
        Ok(Some(_plain)) => Ok(()),
        _ => Err(SyncError::unreadable(path, "damaged")),
    }
}

/// Whether this vault holds the record of picture `object` as a gone marker.
fn record_gone(vault: &Vault, object: Object) -> bool {
    matches!(
        vault.read(ObjectKind::Attachment, &Id::<()>::from_bytes(object.id)),
        Ok(Some(plain)) if matches!(AttachmentRecord::read(&plain), Ok(AttachmentRecord::Gone(_)))
    )
}

/// Whether two blobs of one id are the same image, whatever their nonces: their contents
/// are compared. `None` unless both open as that blob, or when one was emptied by a purge
/// and the other still holds the picture: that is a removal, decided by the merge.
pub(crate) fn same_blob(vault: &Vault, object: Object, ours: &[u8], theirs: &[u8]) -> Option<bool> {
    let open = |sealed| match peek::open_theirs(vault, object, sealed) {
        Ok(Some(plain)) => Some(plain),
        _ => None,
    };
    let (ours, theirs) = (open(ours)?, open(theirs)?);
    if ours.is_empty() != theirs.is_empty() {
        return None;
    }
    Some(ours == theirs)
}

/// Whether two sealed attachment records hold the same contents; neither may be damaged.
pub(crate) fn same_contents(vault: &Vault, object: Object, ours: &[u8], theirs: &[u8]) -> bool {
    let plain = |sealed| match peek::open_theirs(vault, object, sealed) {
        Ok(Some(plain)) => Some(plain),
        _ => None,
    };
    matches!((plain(ours), plain(theirs)), (Some(a), Some(b)) if a == b)
}

/// Sets a damaged image blob aside under `kept/`, named as the re-key carry names one, so the
/// good copy can take its place.
pub(crate) fn set_aside(paths: &Paths, object: Object, sealed: &[u8]) -> Result<(), AppError> {
    if kept_copy(&paths.kept(), object, sealed) {
        return Ok(());
    }
    let name = crate::paths::free_damaged_name(&paths.kept(), ObjectKind::Blob, &object.id)?;
    fsx::write_atomic(&name, sealed)?;
    log::warn!("sync set a damaged image aside under local/kept");
    Ok(())
}

/// Whether `kept` already holds these bytes as a damaged copy of this blob: a failed install
/// sets the blob aside again each round, and the same bytes are kept once.
fn kept_copy(kept: &Path, object: Object, sealed: &[u8]) -> bool {
    let folder = ObjectKind::Blob.folder().unwrap_or_default();
    let prefix = format!("{folder}-{}-damaged", Id::<()>::from_bytes(object.id));
    fs::read_dir(kept)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            entry.file_name().to_string_lossy().starts_with(&prefix)
                && fs::read(entry.path()).is_ok_and(|bytes| bytes == sealed)
        })
}

/// What a blob version is for the sync: `Gone` when it opens empty (a purge emptied it), `Live`
/// when it opens as this blob, `Unreadable` when it is damaged, `Sealed` when this vault cannot
/// tell.
pub(crate) fn blob_content(vault: &Vault, object: Object, sealed: &[u8]) -> Content {
    match peek::open_theirs(vault, object, sealed) {
        Ok(Some(plain)) if plain.is_empty() => Content::Gone,
        Ok(Some(_plain)) => Content::Live,
        Ok(None) => Content::Unreadable,
        Err(_) => Content::Sealed,
    }
}

/// The kinds whose versions [`content`] judges: pictures, and pins (ADR 0029).
pub(crate) const CONTENT_KINDS: [ObjectKind; 3] =
    [ObjectKind::Attachment, ObjectKind::Blob, ObjectKind::Pin];

/// The sync state an attachment record stands for: a gone marker is a removal, a live
/// record is a live one; anything else is left to the key holder (`Sealed`).
pub(crate) fn content(vault: &Vault, object: Object, sealed: &[u8]) -> Content {
    if object.kind == ObjectKind::Blob {
        return blob_content(vault, object, sealed);
    }
    if object.kind == ObjectKind::Pin {
        return super::pin::content(vault, object, sealed);
    }
    match peek::open_theirs(vault, object, sealed) {
        Ok(Some(plain)) => match AttachmentRecord::read(&plain) {
            Ok(AttachmentRecord::Gone(_)) => Content::Gone,
            Ok(AttachmentRecord::Live(_)) => Content::Live,
            Ok(AttachmentRecord::Other(_)) | Err(_) => Content::Sealed,
        },
        Ok(None) => Content::Unreadable,
        Err(_) => Content::Sealed,
    }
}

#[cfg(test)]
mod tests;
