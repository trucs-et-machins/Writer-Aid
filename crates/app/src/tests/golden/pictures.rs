//! The pictures of format-2-h (ADR 0027, ADR 0029), synthetic: one picture kept with its full
//! blob, and one purged, as a purge leaves it once finished: its gone marker and an emptied blob.

use serde_json::{Value, json};
use wa_domain::{Attachment, AttachmentRecord, AttachmentTombstone, Extra, Id, Timestamp};
use wa_vault::{ObjectKind, Vault, empty_blob, write_new_object};

use crate::attachments::read::sha256_hex;

/// The bytes of the picture that stays.
const KEPT: &[u8] = b"synthetic kept picture";
/// The bytes of the picture that was purged, before its blob was emptied.
const PURGED: &[u8] = b"synthetic purged picture";
/// The id of the kept picture.
const KEPT_ID: [u8; 16] = [0x41; 16];
/// The id of the purged picture.
const PURGED_ID: [u8; 16] = [0x42; 16];

/// Writes the pictures of format-2-h into `vault`.
pub(super) fn fill(vault: &Vault) {
    let kept = Attachment {
        id: Some(Id::<()>::from_bytes(KEPT_ID)),
        name: Some("Harbour map".to_owned()),
        mime: "image/png".to_owned(),
        width: 4,
        height: 3,
        bytes: u64::try_from(KEPT.len()).unwrap(),
        sha256: sha256_hex(KEPT),
        created: Timestamp::from_millis(7),
        extra: Extra::new(),
    };
    let record = AttachmentRecord::Live(Box::new(kept)).write().unwrap();
    vault
        .write(
            ObjectKind::Attachment,
            &Id::<()>::from_bytes(KEPT_ID),
            &record,
        )
        .unwrap();
    write_new_object(
        vault,
        ObjectKind::Blob,
        &Id::<()>::from_bytes(KEPT_ID),
        KEPT,
    )
    .unwrap();
    let marker = AttachmentTombstone {
        id: Some(Id::<()>::from_bytes(PURGED_ID)),
        deleted: Timestamp::from_millis(9),
        extra: Extra::new(),
    };
    let marker_record = AttachmentRecord::Gone(Box::new(marker)).write().unwrap();
    vault
        .write(
            ObjectKind::Attachment,
            &Id::<()>::from_bytes(PURGED_ID),
            &marker_record,
        )
        .unwrap();
    write_new_object(
        vault,
        ObjectKind::Blob,
        &Id::<()>::from_bytes(PURGED_ID),
        PURGED,
    )
    .unwrap();
    empty_blob(vault, &Id::<()>::from_bytes(PURGED_ID)).unwrap();
}

/// What a fixture records for the file `plain` of `kind`: a blob by its size, which is never
/// read as text, anything else as its JSON.
pub(super) fn value_of(kind: ObjectKind, plain: &[u8]) -> Value {
    if matches!(kind, ObjectKind::Blob) {
        json!({ "bytes": plain.len() })
    } else {
        serde_json::from_slice(plain).unwrap()
    }
}
