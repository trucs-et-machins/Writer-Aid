//! Remove-old and images (ADR 0027). The laptop holds an image in the old key generation
//! and re-keys through an app that does not sync images, so the new generation lacks it.
//! The phones follow, and catch-up carries the image into their new folder.

use std::fs;

use secrecy::SecretString;
use wa_api::{ApiError, ConfirmRemoveOldVault, LockVault, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// The raw id of the image the tests write.
const IMAGE: [u8; 16] = [9; 16];

/// Writes an image into the locked `device`'s folder: its metadata (`state`) and bytes.
fn picture_on(device: &Device, state: &str) {
    device.ask(&LockVault).unwrap();
    let pass = SecretString::from(PASSPHRASE.to_owned());
    let vault = Vault::unlock(&device.manager.paths.vault(), &pass).unwrap();
    let id = Id::<()>::from_bytes(IMAGE);
    let meta = format!(r#"{{"state":"{state}","name":"Map","id":"{id}"}}"#);
    write_new_object(&vault, ObjectKind::Attachment, &id, meta.as_bytes()).unwrap();
    write_new_object(&vault, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

/// Re-keys from the laptop with `state` for its image; the two others follow. The laptop
/// is open, with the new generation in use.
fn rekeyed(cloud: &Cloud, state: &str) -> (Device, Device, Device) {
    let (laptop, phone, tablet) = three(cloud);
    picture_on(&laptop, state);
    picture_on(&phone, state);
    for device in [&laptop, &phone, &tablet] {
        sync(device, cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    for device in [&phone, &tablet] {
        sync(device, cloud);
        unlock(device, PASSPHRASE).unwrap();
        relock(device, NEW).unwrap();
        sync(device, cloud);
        sync(device, cloud);
    }
    sync(&laptop, cloud);
    sync(&laptop, cloud);
    (laptop, phone, tablet)
}

#[test]
fn remove_old_names_a_lost_image_and_goes_on_once_the_writer_confirms_it() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live");
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = refused else {
        panic!("a lost image refuses with its list: {refused:?}");
    };
    let id = Id::<()>::from_bytes(IMAGE).to_string();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].id, id);
    assert_eq!(
        images[0].name.as_deref(),
        Some("Map"),
        "its metadata can be read"
    );
    assert!(images[0].bytes > 0);
    let wrong = ConfirmRemoveOldVault {
        acknowledge: vec![],
    };
    assert!(
        laptop.ask(&wrong).is_err(),
        "an empty confirmation is not the list"
    );
    let removed = laptop
        .ask(&ConfirmRemoveOldVault {
            acknowledge: vec![id],
        })
        .unwrap();
    assert!(
        !removed.old_folder,
        "the old folder went after the confirmation"
    );
    assert!(!cloud.files().is_empty());
}

#[test]
fn a_gone_marker_does_not_hold_up_remove_old() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone");
    let removed = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!removed.old_folder);
}

#[test]
fn a_kept_image_refuses_remove_old_with_its_own_reason() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live");
    let older = laptop.manager.paths.older();
    let kept = older[0].kept();
    fs::create_dir_all(&kept).unwrap();
    wa_vault::fsx::write_atomic(&kept.join("blobs-aaaa-stale.wa"), b"set aside").unwrap();
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    assert_eq!(refused, ApiError::RemoveOld(RemoveOldRefusal::KeptHere));
}

#[test]
fn a_phone_that_followed_holds_the_image_in_its_new_folder() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = rekeyed(&cloud, "live");
    relock(&phone, NEW).unwrap();
    let pass = SecretString::from(NEW.to_owned());
    let vault = Vault::unlock(&phone.manager.paths.vault(), &pass).unwrap();
    let id = Id::<()>::from_bytes(IMAGE);
    let blob = read_stored(&vault, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
}
