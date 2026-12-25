//! The bytes of a stored picture, for the screens. A picture's bytes leave only when their
//! length and SHA-256 match its record; a record over the stored limit is never read.

use sha2::{Digest as _, Sha256};
use wa_api::ApiError;
use wa_domain::{Attachment, AttachmentRecord, Id, PictureState, STORED_MAX};
use wa_vault::{ObjectKind, Vault, Zeroizing, read_stored};

use super::records::{Records, picture_of};

/// The SHA-256 of `bytes`, as lower-case hex.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .flat_map(|byte| [nibble(byte >> 4), nibble(byte & 0x0F)])
        .collect()
}

/// The lower-case hex digit of a value from 0 to 15.
fn nibble(value: u8) -> char {
    char::from_digit(u32::from(value), 16).unwrap_or('0')
}

/// The stored bytes of picture `id`, checked against its record.
///
/// # Errors
/// Those of [`stored_of`], and [`ApiError::PictureDamaged`] when the bytes do not match the
/// record.
#[cfg(test)]
pub(crate) fn bytes_of(
    vault: &Vault,
    records: &Records,
    id: [u8; 16],
) -> Result<Zeroizing<Vec<u8>>, ApiError> {
    let (plain, picture) = stored_of(vault, records, id)?;
    if matches_record(&plain, &picture) {
        Ok(plain)
    } else {
        Err(ApiError::PictureDamaged)
    }
}

/// The bytes of picture `id` and its record, not yet checked against each other, so that the
/// caller can hash them without the session lock.
///
/// # Errors
/// [`ApiError::PictureNotHere`] while the bytes are not on this device, [`ApiError::PictureRemoved`]
/// for a gone marker, [`ApiError::PictureDamaged`] when the blob does not open.
pub(crate) fn stored_of(
    vault: &Vault,
    records: &Records,
    id: [u8; 16],
) -> Result<(Zeroizing<Vec<u8>>, Attachment), ApiError> {
    match picture_of(vault, records, &id) {
        PictureState::NotYet => Err(ApiError::PictureNotHere),
        PictureState::Removed => Err(ApiError::PictureRemoved),
        PictureState::Damaged | PictureState::Here => here(vault, records, id),
    }
}

/// Reads the bytes of a picture whose blob file is there.
fn here(
    vault: &Vault,
    records: &Records,
    id: [u8; 16],
) -> Result<(Zeroizing<Vec<u8>>, Attachment), ApiError> {
    let Some(AttachmentRecord::Live(picture)) = records.get(&id) else {
        return Err(ApiError::PictureNotHere);
    };
    if picture.bytes > STORED_MAX {
        return Err(ApiError::PictureDamaged);
    }
    match read_stored(vault, ObjectKind::Blob, &Id::<()>::from_bytes(id)) {
        Ok(Some(plain)) => Ok((plain, picture.as_ref().clone())),
        Ok(None) => Err(ApiError::PictureNotHere),
        Err(_err) => Err(ApiError::PictureDamaged),
    }
}

/// Whether `plain` has the length and the SHA-256 that `picture` records.
pub(crate) fn matches_record(plain: &[u8], picture: &Attachment) -> bool {
    u64::try_from(plain.len()).is_ok_and(|len| len == picture.bytes)
        && sha256_hex(plain) == picture.sha256
}
