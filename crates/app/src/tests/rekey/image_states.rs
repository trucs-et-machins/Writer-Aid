//! The states an image can be in across a re-key (ADR 0027), through the real paths: an
//! image tried once per unlock, a gone image's set-aside copy, and metadata whose blob is
//! missing. The scenarios are those of `images.rs`.

use std::fs;
use std::path::Path;

use wa_api::{ApiError, LockVault, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;
use wa_vault::fsx;

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::{IMAGE, new_image_opens, picture_on, rekeyed, without_sync_place};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// The blob file of the image in the folder `vault`.
fn blob_in(vault: &Path) -> std::path::PathBuf {
    vault
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)))
}

/// Replaces the blob of the image in the phone's folder, before it follows, with bytes that
/// do not open: the old generation's copy the follow carries.
fn damage_old_blob(phone: &Device) {
    let file = blob_in(&phone.manager.paths.vault());
    fsx::write_atomic(&file, b"not an envelope at all").unwrap();
}

/// How many image carries this device's open session has run.
fn passes(device: &Device) -> u32 {
    let mut inner = device.manager.lock();
    inner.session.unlocked_mut().unwrap().image_passes
}

/// A re-key where only the phone holds the image, and its copy cannot be read: no device
/// or the place holds a copy that opens, so the image stays pending.
fn pending_on_phone(cloud: &Cloud) -> (Device, Device, Device) {
    let (laptop, phone, tablet) = three(cloud);
    for device in [&laptop, &phone, &tablet] {
        sync(device, cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    picture_on(&phone, "live");
    damage_old_blob(&phone);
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
    (laptop, phone, tablet)
}

#[test]
fn a_pending_image_is_tried_once_per_unlock() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = pending_on_phone(&cloud);
    unlock(&phone, NEW).unwrap();
    assert_eq!(passes(&phone), 1, "the first round tries the image");
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    assert_eq!(passes(&phone), 1, "later rounds of this unlock do not");
    assert!(!new_image_opens(&phone), "still pending: no copy anywhere");
    phone.ask(&LockVault).unwrap();
    unlock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    assert_eq!(
        passes(&phone),
        1,
        "the next unlock tries the image once more"
    );
}

#[test]
fn a_gone_image_set_aside_by_a_race_is_never_listed_as_lost() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let object = Id::<()>::from_bytes(IMAGE);
    let kept = laptop.manager.paths.older()[0].kept();
    fs::create_dir_all(&kept).unwrap();
    fsx::write_atomic(&kept.join(format!("blobs-{object}-stale.wa")), b"set aside").unwrap();
    laptop.ask(&LockVault).unwrap();
    let mut gone = vec![(laptop.manager.paths.vault(), vec!["blobs", "attachments"])];
    gone.extend(
        laptop
            .manager
            .paths
            .older()
            .iter()
            .map(|slot| (slot.vault(), vec!["blobs"])),
    );
    for (folder, kinds) in gone {
        for kind in kinds {
            let file = folder.join(kind).join(format!("{object}.wa"));
            if file.is_file() {
                fs::remove_file(file).unwrap();
            }
        }
    }
    unlock(&laptop, NEW).unwrap();
    let removed = laptop.ask(&RemoveOldVault);
    assert!(
        removed.is_ok(),
        "a gone image is not lost, whatever its set-aside copy: {removed:?}"
    );
}

#[test]
fn metadata_without_its_blob_is_not_present_and_is_listed_as_lost() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    without_sync_place(&laptop);
    laptop.ask(&LockVault).unwrap();
    fs::remove_file(blob_in(&laptop.manager.paths.vault())).unwrap();
    for slot in laptop.manager.paths.older() {
        if blob_in(&slot.vault()).is_file() {
            fs::remove_file(blob_in(&slot.vault())).unwrap();
        }
    }
    unlock(&laptop, NEW).unwrap();
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = refused else {
        panic!("the image has no blob anywhere: {refused:?}");
    };
    assert_eq!(images.len(), 1);
    assert!(!new_image_opens(&laptop), "the new folder lacks the blob");
}
