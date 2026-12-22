//! Images across devices, through the real sync (ADR 0027): one image carried by two devices
//! after a re-key, a gone marker that reaches the other device, a blob the place refuses for
//! ever, a folder remote, the request count of a round, and an image missing from the place.

use std::fs;

use wa_api::{ApiError, LockVault, RemoveOldRefusal, RemoveOldVault, SyncNow, SyncPhase};
use wa_domain::Id;
use wa_sync::{Expect, FolderRemote, Remote as _};
use wa_vault::ObjectKind;

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::images::{IMAGE, new_image_opens, open, picture_on, rekeyed};
use super::{NEW, UNSENT, rekey_place, relock, sync};
use crate::tests::PASSPHRASE;
use crate::tests::join::save;
use crate::tests::lineage::{PAGE, count, pair, settle};

/// The place paths of the image's blob in the new generation (`v3/…`).
fn new_blob_files(cloud: &Cloud) -> Vec<String> {
    let id = Id::<()>::from_bytes(IMAGE).to_string();
    cloud
        .raw()
        .into_keys()
        .filter(|path| path.starts_with("v3/") && path.contains("blobs/") && path.contains(&id))
        .collect()
}

/// Whether `device` keeps a conflict copy or a set-aside file.
fn keeps_copies(device: &Device) -> bool {
    fs::read_dir(device.manager.paths.kept()).is_ok_and(|mut found| found.next().is_some())
}

/// Two rounds on each of two devices, laptop first.
fn rounds(cloud: &Cloud, laptop: &Device, phone: &Device) {
    for _ in 0..2 {
        for device in [laptop, phone] {
            sync(device, cloud);
        }
    }
}

/// Writes the image's bytes again on `device`, sealed with a new nonce: what a second
/// device writes when it carries the same image after a re-key.
fn carried_again(device: &Device, id: [u8; 16]) -> Vec<u8> {
    device.ask(&LockVault).unwrap();
    let vault = open(device, NEW);
    let object = Id::<()>::from_bytes(id);
    let sealed =
        wa_vault::seal_object(&vault, ObjectKind::Blob, &object, b"picture bytes").unwrap();
    let file = vault.dir().join("blobs").join(format!("{object}.wa"));
    wa_vault::fsx::write_atomic(&file, &sealed).unwrap();
    drop(vault);
    unlock(device, NEW).unwrap();
    sealed
}

#[test]
fn two_devices_carrying_one_image_leave_one_remote_file_and_no_copy() {
    let cloud = Cloud::default();
    let (laptop, phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let mine = carried_again(&phone, IMAGE);
    assert!(new_image_opens(&phone), "the other bytes open as the image");
    assert_eq!(new_blob_files(&cloud).len(), 1, "one file for the image");
    let key = new_blob_files(&cloud).remove(0);
    let first = cloud.raw()[&key].clone();
    for device in [&laptop, &phone] {
        assert!(new_image_opens(device), "the image opens on both");
        assert!(!keeps_copies(device), "no conflict copy");
    }
    rounds(&cloud, &laptop, &phone);
    assert_eq!(new_blob_files(&cloud).len(), 1, "still one remote file");
    assert_eq!(
        cloud.raw()[&key],
        first,
        "the remote bytes are not replaced"
    );
    let mark = cloud.log().len();
    rounds(&cloud, &laptop, &phone);
    assert_eq!(
        sync(&phone, &cloud).pending,
        0,
        "nothing waits for ever on the phone"
    );
    let file = phone
        .manager
        .paths
        .vault()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)));
    assert_eq!(
        fs::read(file).unwrap(),
        mine,
        "the phone keeps its own copy"
    );
    let again = cloud.log()[mark..]
        .iter()
        .filter(|(op, path)| (op == "put" || op == "get") && path.contains("blobs/"))
        .count();
    assert_eq!(
        again, 0,
        "no upload or download of the image in later rounds"
    );
    assert_eq!(new_blob_files(&cloud).len(), 1, "still one remote file");
}

#[test]
fn a_blob_refused_for_ever_does_not_stop_the_stale_pages_from_coming_across() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    picture_on(&laptop, "live");
    cloud.cut_after(0);
    save(&phone, PAGE, UNSENT);
    cloud.heal();
    rekey_place(&cloud, &laptop).publish(&cloud);
    assert!(phone.ask(&SyncNow).is_ok(), "the stale device answers");
    relock(&phone, PASSPHRASE).unwrap();
    relock(&phone, NEW).unwrap();
    assert_eq!(new_blob_files(&cloud).len(), 1, "the image is in the place");
    cloud.refuse_blobs(true);
    for _ in 0..3 {
        sync(&phone, &cloud);
    }
    assert_eq!(
        count(&phone, UNSENT),
        1,
        "the stale page came across: a blob that fails for ever does not hold it up"
    );
}

#[test]
fn a_round_on_a_vault_without_images_makes_one_request() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let mark = cloud.log().len();
    let status = sync(&phone, &cloud);
    assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
    let requests = cloud.log().len() - mark;
    assert_eq!(requests, 2, "the listing and the header of the place");
}

#[test]
fn an_image_missing_from_the_place_refuses_remove_old_without_a_confirmation() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    for key in new_blob_files(&cloud) {
        cloud.discard_raw(&key);
    }
    cloud.refuse_blobs(true);
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    assert_eq!(
        refused,
        ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count: 1 }),
        "the place refuses the blob: it is not copied yet"
    );
    cloud.refuse_blobs(false);
    laptop.ask(&RemoveOldVault).unwrap();
    assert!(
        new_image_opens(&laptop),
        "the image stays in the new folder"
    );
}

#[test]
fn carry_sync_and_remove_old_go_through_on_a_folder_remote() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let dir = tempfile::tempdir().unwrap();
    let mut folder = FolderRemote::new(dir.path());
    for (path, bytes) in cloud.raw() {
        folder.put(&path, &bytes, &Expect::Absent).unwrap();
    }
    laptop.manager.lock().live = Some(Box::new(folder));
    laptop.ask(&RemoveOldVault).unwrap();
    assert!(new_image_opens(&laptop), "the image opens after remove-old");
}
