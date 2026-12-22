//! A picture carried into the new folder while a session is open is held by that session
//! without a new unlock (ADR 0027). Each test removes the picture from the new folder first,
//! so only the carry can bring it back: no sync round runs in between.

use std::fs;

use wa_api::{LockVault, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{Vault, fsx};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::NEW;
use super::images::{IMAGE, rekeyed, without_sync_place};
use super::sync;
use crate::session::follow::STALE;

/// How many picture records the open session of `device` holds.
fn held(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    inner.session.unlocked_mut().unwrap().images.len()
}

/// The file name of the picture's metadata and bytes.
fn picture_name() -> String {
    format!("{}.wa", Id::<()>::from_bytes(IMAGE))
}

/// Removes the picture's metadata and bytes from the locked `device`'s new folder, then
/// unlocks it again, so the session starts without the picture.
fn forget_picture_in_new_folder(device: &Device) {
    device.ask(&LockVault).unwrap();
    for folder in ["attachments", "blobs"] {
        fs::remove_file(
            device
                .manager
                .paths
                .vault()
                .join(folder)
                .join(picture_name()),
        )
        .unwrap();
    }
    unlock(device, NEW).unwrap();
}

#[test]
fn a_picture_carried_by_remove_old_is_held_without_a_new_unlock() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    without_sync_place(&laptop);
    forget_picture_in_new_folder(&laptop);
    assert_eq!(held(&laptop), 0, "nothing held before the carry");
    laptop.ask(&RemoveOldVault).unwrap();
    assert_eq!(held(&laptop), 1, "the carried picture is held");
}

#[test]
fn a_picture_carried_by_the_stale_import_is_held_without_a_new_unlock() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let older = phone.manager.paths.older()[0].vault();
    let old_id = Vault::read_header(&older).unwrap().vault_id();
    let note = serde_json::to_vec(&old_id).unwrap();
    fsx::write_atomic(&phone.manager.paths.local().join(STALE), &note).unwrap();
    let new_copies = |keys: Vec<String>| {
        keys.into_iter()
            .filter(|key| key.starts_with("v3/") && key.contains(&picture_name()))
            .collect::<Vec<_>>()
    };
    for key in new_copies(cloud.raw().into_keys().collect()) {
        cloud.discard_raw(&key);
    }
    assert!(
        new_copies(cloud.raw().into_keys().collect()).is_empty(),
        "the place lost the picture"
    );
    forget_picture_in_new_folder(&phone);
    assert_eq!(held(&phone), 0, "nothing held before the import");
    sync(&phone, &cloud);
    assert_eq!(held(&phone), 1, "the carried picture is held");
}
