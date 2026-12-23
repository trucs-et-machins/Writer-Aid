//! A re-key carries a purged picture as purged and a kept picture as kept (ADR 0027): the
//! gone marker of the purged one stays, its bytes do not come back, and the kept one opens in
//! the new generation with its bytes.

use wa_api::LockVault;
use wa_domain::{Attachment, AttachmentRecord, AttachmentTombstone, Extra, Id, Timestamp};
use wa_vault::{ObjectKind, Vault, empty_blob, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::open;
use super::{NEW, relock, sync};
use crate::attachments::read::sha256_hex;
use crate::tests::PASSPHRASE;

/// The bytes of the picture that stays.
const KEPT: &[u8] = b"synthetic kept picture";
/// The bytes of the picture that is purged.
const PURGED: &[u8] = b"synthetic purged picture";
/// The id of the kept picture.
const KEPT_ID: [u8; 16] = [0x51; 16];
/// The id of the purged picture.
const PURGED_ID: [u8; 16] = [0x52; 16];

/// Writes a kept picture, and a purged one as a purge leaves it, into the locked `device`.
fn pictures_on(device: &Device) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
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
    write_record(&vault, KEPT_ID, &AttachmentRecord::Live(Box::new(kept)));
    write_new_object(&vault, ObjectKind::Blob, &id(KEPT_ID), KEPT).unwrap();
    let marker = AttachmentTombstone {
        id: Some(id(PURGED_ID)),
        deleted: Timestamp::from_millis(9),
        extra: Extra::new(),
    };
    write_record(&vault, PURGED_ID, &AttachmentRecord::Gone(Box::new(marker)));
    write_new_object(&vault, ObjectKind::Blob, &id(PURGED_ID), PURGED).unwrap();
    empty_blob(&vault, &id(PURGED_ID)).unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

/// The object id of a raw picture id.
fn id(raw: [u8; 16]) -> Id<()> {
    Id::from_bytes(raw)
}

/// Writes the metadata record `record` of picture `raw` into `vault`.
fn write_record(vault: &Vault, raw: [u8; 16], record: &AttachmentRecord) {
    let bytes = record.write().unwrap();
    vault
        .write(ObjectKind::Attachment, &id(raw), &bytes)
        .unwrap();
}

#[test]
fn a_purged_picture_stays_purged_and_a_kept_one_opens_after_a_re_key() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    pictures_on(&laptop);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    for device in [&phone, &tablet] {
        sync(device, &cloud);
        unlock(device, PASSPHRASE).unwrap();
        relock(device, NEW).unwrap();
        sync(device, &cloud);
        sync(device, &cloud);
    }
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);

    assert_carried(&laptop, "laptop");
    assert_carried(&phone, "phone");
    assert_carried(&tablet, "tablet");
}

/// Checks the new generation of `device`, which must be unlocked with the new passphrase. Every
/// device holds the purged picture's gone marker and its blob, present and empty: a purge syncs
/// its marker and its emptied blob to all devices, and no device has a reason to lack the blob
/// of a purged picture, so a missing blob fails here. The kept picture's blob holds its bytes.
fn assert_carried(device: &Device, name: &str) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, NEW);
    let marker = read_stored(&vault, ObjectKind::Attachment, &id(PURGED_ID)).unwrap();
    let marker = marker.unwrap_or_else(|| panic!("{name}: the marker is carried"));
    let marker = AttachmentRecord::read(&marker).unwrap();
    assert!(
        matches!(marker, AttachmentRecord::Gone(_)),
        "{name}: the purged picture is still a gone marker"
    );
    let blob = read_stored(&vault, ObjectKind::Blob, &id(PURGED_ID)).unwrap();
    assert!(
        blob.is_some_and(|bytes| bytes.is_empty()),
        "{name}: the emptied blob is present and empty"
    );
    let kept = read_stored(&vault, ObjectKind::Blob, &id(KEPT_ID)).unwrap();
    assert!(
        kept.is_some_and(|bytes| bytes.as_slice() == KEPT),
        "{name}: the kept picture opens with its bytes"
    );
    drop(vault);
    unlock(device, NEW).unwrap();
}
