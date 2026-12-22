//! Images across a re-key (ADR 0027), through the real paths: a laptop and two phones share
//! one place; each holds the image in its old key generation, and the re-key is made by the
//! laptop. Catch-up runs from the stale import after a round, and remove-old checks the
//! result.

use std::fs;

use secrecy::SecretString;
use serde_json::json;
use wa_api::{
    ApiError, ConfirmRemoveOldVault, LockVault, RemoteKind, RemoveOldRefusal, RemoveOldVault,
    Request,
};
use wa_domain::{Id, Timestamp};
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// The raw id of the image the tests write.
pub(super) const IMAGE: [u8; 16] = [9; 16];

/// Writes an image into the locked `device`'s folder: its metadata (`state`) and bytes, unless
/// a sync already brought them (blobs and metadata are synced now).
pub(super) fn picture_on(device: &Device, state: &str) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    let id = Id::<()>::from_bytes(IMAGE);
    let meta = format!(r#"{{"state":"{state}","name":"Map","id":"{id}"}}"#);
    if vault.holds_file(ObjectKind::Attachment, &id) {
        let held = read_stored(&vault, ObjectKind::Attachment, &id)
            .unwrap()
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(held.as_slice()).unwrap();
        assert_eq!(
            json["state"], state,
            "the metadata found is the state asked for"
        );
    } else {
        write_new_object(&vault, ObjectKind::Attachment, &id, meta.as_bytes()).unwrap();
    }
    if !vault.holds_file(ObjectKind::Blob, &id) {
        write_new_object(&vault, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    }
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
fn remove_old_goes_on_once_the_image_reached_the_place() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let name = format!("{}.wa", Id::<()>::from_bytes(IMAGE));
    let placed = |folder: &str| {
        cloud
            .raw()
            .keys()
            .any(|path| path.ends_with(&format!("{folder}/{name}")))
    };
    assert!(
        placed("attachments") && placed("blobs"),
        "the place lists both files"
    );
    let removed = laptop.ask(&RemoveOldVault).unwrap();
    assert!(
        !removed.old_folder,
        "the image is in the place: nothing waits"
    );
    assert!(
        new_image_opens(&laptop),
        "the image stays in the new folder"
    );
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
    laptop.ask(&RemoveOldVault).unwrap();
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
fn the_published_state_follows_the_picture_into_the_new_generation() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let mut inner = laptop.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let mut send = |name: &str, args| {
        open.workspace
            .handle(
                &Request {
                    name: name.to_owned(),
                    args,
                },
                Timestamp::from_millis(1_000),
            )
            .unwrap()
    };
    let page = send(
        "page.create",
        json!({"kind": "map", "title": "Harbour", "parent": null, "after": null}),
    );
    send(
        "map.set_image",
        json!({"id": page, "base": null, "image": Id::<()>::from_bytes(IMAGE)}),
    );
    assert_eq!(
        send("map.get", json!({"id": page}))["picture"]["state"],
        "here"
    );
}
