//! The state of a picture as this device holds it: the record from memory and a file check.

use wa_domain::Id;
use wa_domain::{BlobFile, PictureState, picture_state};
use wa_vault::{ObjectKind, Vault};

use super::records::Records;

/// Where picture `id` stands. Only the blob's file name is checked; the blob is not opened,
/// so `Damaged` is never reported here.
pub(crate) fn picture_of(vault: &Vault, records: &Records, id: &[u8; 16]) -> PictureState {
    let blob = if vault.holds_file(ObjectKind::Blob, &Id::<()>::from_bytes(*id)) {
        BlobFile::Present
    } else {
        BlobFile::Absent
    };
    picture_state(records.get(id), blob)
}
