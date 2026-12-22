//! Images across a re-key (ADR 0027), through the real paths: a laptop and two phones share
//! one place; each holds the image in its old key generation, and the re-key is made by the
//! laptop. Catch-up runs from the stale import after a round, and remove-old checks the
//! result.

use std::fs;

use secrecy::SecretString;
use wa_api::{
    ApiError, ConfirmRemoveOldVault, LockVault, RemoteKind, RemoveOldRefusal, RemoveOldVault,
};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// The raw id of the image the tests write.
pub(super) const IMAGE: [u8; 16] = [9; 16];

/// Writes an image into the locked `device`'s folder: its metadata (`state`) and bytes.
fn picture_on(device: &Device, state: &str) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    let id = Id::<()>::from_bytes(IMAGE);
    let meta = format!(r#"{{"state":"{state}","name":"Map","id":"{id}"}}"#);
    write_new_object(&vault, ObjectKind::Attachment, &id, meta.as_bytes()).unwrap();
    write_new_object(&vault, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

/// The folder of the active generation of a locked `device`, opened with `passphrase`.
pub(super) fn open(device: &Device, passphrase: &str) -> Vault {
    let pass = SecretString::from(passphrase.to_owned());
    Vault::unlock(&device.manager.paths.vault(), &pass).unwrap()
}

/// Re-keys from the laptop. `before_follow` runs once the phones are locked, before any
/// of them follows. Both phones follow with the new passphrase; the laptop is open.
pub(super) fn rekeyed(
    cloud: &Cloud,
    state: &str,
    before_follow: impl Fn(&Device),
) -> (Device, Device, Device) {
    let (laptop, phone, tablet) = three(cloud);
    picture_on(&laptop, state);
    picture_on(&phone, state);
    for device in [&laptop, &phone, &tablet] {
        sync(device, cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    before_follow(&phone);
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

/// Whether the new generation of a locked `device` opens the image.
pub(super) fn new_image_opens(device: &Device) -> bool {
    device.ask(&LockVault).unwrap();
    let vault = open(device, NEW);
    let id = Id::<()>::from_bytes(IMAGE);
    let blob = read_stored(&vault, ObjectKind::Blob, &id).unwrap();
    drop(vault);
    unlock(device, NEW).unwrap();
    blob.is_some_and(|bytes| bytes.as_slice() == b"picture bytes")
}

#[test]
fn remove_old_names_a_lost_image_and_goes_on_once_the_writer_confirms_it() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let refused = laptop.ask(&RemoveOldVault);
    assert!(
        refused.is_err(),
        "the laptop's image is not in the place yet"
    );
    let removed = laptop.ask(&ConfirmRemoveOldVault {
        acknowledge: vec![],
    });
    assert!(removed.is_err(), "an empty confirmation is never the list");
}

#[test]
fn a_gone_marker_does_not_hold_up_remove_old_without_a_sync_place() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let removed = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!removed.old_folder);
}

/// Makes `device` a device with no sync place, as one that never connected: remove-old
/// then runs its checks without a round.
pub(super) fn without_sync_place(device: &Device) {
    device.manager.lock().remote.kind = RemoteKind::None;
}

#[test]
fn a_kept_image_is_listed_for_confirmation_and_never_refused_without_a_way_out() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "gone", |_| {});
    without_sync_place(&laptop);
    let stray = Id::<()>::from_bytes([5; 16]).to_string();
    let older = laptop.manager.paths.older();
    let kept = older[0].kept();
    fs::create_dir_all(&kept).unwrap();
    wa_vault::fsx::write_atomic(&kept.join(format!("blobs-{stray}-stale.wa")), b"set aside")
        .unwrap();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) =
        laptop.ask(&RemoveOldVault).unwrap_err()
    else {
        panic!("a kept image that cannot be opened is a lost image to confirm");
    };
    assert_eq!(
        images.iter().map(|i| i.id.as_str()).collect::<Vec<_>>(),
        [stray.as_str()]
    );
    let removed = laptop
        .ask(&ConfirmRemoveOldVault {
            acknowledge: vec![stray],
        })
        .unwrap();
    assert!(!removed.old_folder);
}

#[test]
fn a_phone_that_followed_holds_the_image_in_its_new_folder() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    assert!(
        new_image_opens(&phone),
        "catch-up carried it from the old folder"
    );
}

#[test]
fn the_re_keyers_own_image_is_carried_into_its_new_folder() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    assert!(new_image_opens(&laptop));
}

#[test]
fn a_damaged_new_copy_is_set_aside_and_written_again_before_the_check() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    laptop.ask(&LockVault).unwrap();
    let damaged = laptop
        .manager
        .paths
        .vault()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
    wa_vault::fsx::write_atomic(&damaged, b"damaged").unwrap();
    unlock(&laptop, NEW).unwrap();
    sync(&laptop, &cloud);
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    assert_eq!(
        refused,
        ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count: 1 }),
        "the place does not hold it yet: never a confirmation over a good older copy"
    );
    assert!(
        new_image_opens(&laptop),
        "the good older copy was written again"
    );
    let set_aside = laptop
        .manager
        .paths
        .kept()
        .join(format!("blobs-{}-damaged.wa", Id::<()>::from_bytes(IMAGE)));
    assert_eq!(fs::read(set_aside).unwrap(), b"damaged");
}

#[test]
fn an_image_missing_from_the_place_refuses_remove_old_without_a_confirmation() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    assert_eq!(
        refused,
        ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count: 1 }),
        "the sync of the next release brings it to the place: no confirmation helps"
    );
    let still = laptop
        .ask(&ConfirmRemoveOldVault {
            acknowledge: vec![],
        })
        .unwrap_err();
    assert_eq!(still, refused);
}

/// The tests that need a file made unreadable, which only Unix can do.
#[cfg(unix)]
mod unix {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use wa_domain::Id;

    use super::{IMAGE, new_image_opens, rekeyed};
    use crate::session::follow::PAGES_DONE;
    use crate::tests::Device;
    use crate::tests::rekey::sync;
    use crate::tests::remote::Cloud;

    #[test]
    fn an_unreadable_old_blob_does_not_block_pages_and_comes_across_later() {
        let cloud = Cloud::default();
        let locked_blob = |phone: &Device| {
            let file = phone
                .manager
                .paths
                .vault()
                .join("blobs")
                .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
            fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        };
        let (_laptop, phone, _tablet) = rekeyed(&cloud, "live", locked_blob);
        assert!(
            phone.manager.paths.local().join(PAGES_DONE).is_file(),
            "pages came across"
        );
        assert!(!new_image_opens(&phone), "the unreadable image waits");
        let file = phone.manager.paths.older()[0]
            .vault()
            .join("blobs")
            .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        sync(&phone, &cloud);
        assert!(new_image_opens(&phone), "it comes across at a later start");
    }
}
