//! A gone image's blob is neither listed as lost nor carried into the new folder (point 11 of
//! the PR 88 fix list): its metadata is a removal, so its bytes are not wanted.

use std::fs;

use wa_api::RemoveOldVault;
use wa_domain::Id;
use wa_vault::{ObjectKind, read_stored};

use super::super::join::unlock;
use super::super::remote::Cloud;
use super::NEW;
use super::images::{IMAGE, open, rekeyed, without_sync_place};

#[test]
fn a_gone_images_blob_is_neither_listed_nor_carried() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    fs::remove_file(laptop.manager.paths.vault().join("blobs").join(&name)).unwrap();
    laptop.ask(&RemoveOldVault).unwrap();
    let id = Id::<()>::from_bytes(IMAGE);
    unlock(&laptop, NEW).unwrap();
    let vault = open(&laptop, NEW);
    assert!(
        read_stored(&vault, ObjectKind::Blob, &id)
            .unwrap()
            .is_none(),
        "the gone image's blob was not carried"
    );
    drop(vault);
}

#[test]
fn a_removed_picture_whose_bytes_never_reached_the_new_place_does_not_hold_up_remove_old() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    let blob = format!("blobs/{name}");
    for (key, _) in cloud.raw() {
        if key.starts_with("v3/") && key.ends_with(&blob) {
            cloud.discard_raw(&key);
        }
    }
    fs::remove_file(laptop.manager.paths.vault().join(&blob)).unwrap();
    laptop.ask(&RemoveOldVault).unwrap();
}
