//! Images across re-keys that other devices made, through the real paths: the race loser,
//! a device away for two re-keys, and a crash between an image's blob and its metadata.

use secrecy::SecretString;
use wa_api::{LockVault, RemoveOldVault, ResumeRekey, StartRekey};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::lineage::{pair, settle};
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::second::{NEWER, follow, start_again};
use super::second_safety::rekeyed_once;
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

/// The place's later generation, where a rival re-key is cut short.
const LATER: &str = "v3/*/vault.json";
const META: &str = r#"{"state":"live","name":"Map"}"#;

/// Writes an image into the locked-then-open `device`, whose folder opens with `pass`.
fn picture_at(device: &Device, pass: &str, id: [u8; 16], blob: &[u8]) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, pass);
    let object = Id::<()>::from_bytes(id);
    write_new_object(&vault, ObjectKind::Attachment, &object, META.as_bytes()).unwrap();
    write_new_object(&vault, ObjectKind::Blob, &object, blob).unwrap();
    drop(vault);
    unlock(device, pass).unwrap();
}

/// The folder of the active generation of a locked `device`, opened with `pass`.
fn open(device: &Device, pass: &str) -> Vault {
    let pass = SecretString::from(pass.to_owned());
    Vault::unlock(&device.manager.paths.vault(), &pass).unwrap()
}

/// What the active generation of `device` holds for `id`: the blob's bytes, and whether
/// its metadata is there. The device is open again afterwards, with `pass`.
fn held(device: &Device, pass: &str, id: [u8; 16]) -> (Option<Vec<u8>>, bool) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, pass);
    let object = Id::<()>::from_bytes(id);
    let blob = read_stored(&vault, ObjectKind::Blob, &object).unwrap();
    let meta = read_stored(&vault, ObjectKind::Attachment, &object).unwrap();
    drop(vault);
    unlock(device, pass).unwrap();
    (blob.map(|bytes| bytes.to_vec()), meta.is_some())
}

#[test]
fn a_race_loser_finds_its_image_in_the_winners_folder() {
    let id = [0x11; 16];
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    picture_at(&phone, NEW, id, b"race bytes");
    let mine = "the phone's own synthetic passphrase";
    cloud.cut_after_put(LATER);
    let call = StartRekey {
        current: NEW.to_owned(),
        new: mine.to_owned(),
    };
    assert!(phone.ask(&call).is_err(), "staged and sent, not switched");
    cloud.heal();
    start_again(&laptop).unwrap();
    confirm(&laptop);
    let _lost = phone
        .ask(&ResumeRekey {
            new: mine.to_owned(),
        })
        .unwrap_err();
    sync(&phone, &cloud);
    relock(&phone, NEWER).unwrap();
    for _ in 0..2 {
        sync(&phone, &cloud);
    }
    assert_eq!(
        held(&phone, NEWER, id).0.as_deref(),
        Some(&b"race bytes"[..])
    );
}

#[test]
fn an_image_held_through_two_re_keys_made_while_away_is_in_the_newest() {
    let id = [0x22; 16];
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    picture_at(&phone, PASSPHRASE, id, b"away bytes");
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEW);
    start_again(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEWER);
    assert_eq!(
        held(&phone, NEWER, id),
        (Some(b"away bytes".to_vec()), true)
    );
    let _attempt = phone.ask(&RemoveOldVault);
    assert_eq!(
        held(&phone, NEWER, id).0.as_deref(),
        Some(&b"away bytes"[..]),
        "remove-old never takes the only copy"
    );
}

#[cfg(unix)]
#[test]
fn a_crash_between_blob_and_metadata_is_finished_by_the_next_import() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let id = [0x33; 16];
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    picture_at(&phone, PASSPHRASE, id, b"crash bytes");
    phone.ask(&LockVault).unwrap();
    let meta = phone
        .manager
        .paths
        .vault()
        .join("attachments")
        .join(format!("{}.wa", Id::<()>::from_bytes(id)));
    fs::set_permissions(&meta, fs::Permissions::from_mode(0o000)).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEW);
    assert_eq!(
        held(&phone, NEW, id),
        (Some(b"crash bytes".to_vec()), false),
        "the blob came across, the metadata did not"
    );
    let old_meta = phone.manager.paths.older()[0]
        .vault()
        .join("attachments")
        .join(format!("{}.wa", Id::<()>::from_bytes(id)));
    fs::set_permissions(&old_meta, fs::Permissions::from_mode(0o644)).unwrap();
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    assert_eq!(held(&phone, NEW, id), (Some(b"crash bytes".to_vec()), true));
}

#[test]
fn with_no_image_known_remove_old_lists_the_place_only_as_a_sync_does() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    for device in [&phone, &tablet] {
        follow(device, &cloud, NEW);
    }
    sync(&laptop, &cloud);
    let before = cloud.listings();
    laptop.ask(&wa_api::SyncNow).unwrap();
    let synced = cloud.listings() - before;
    let again = cloud.listings();
    laptop.ask(&RemoveOldVault).unwrap();
    let removed = cloud.listings() - again;
    eprintln!("LISTINGS sync={synced} remove_old={removed}");
    assert_eq!(
        removed,
        synced + 1,
        "the older folder's own listing, and no shared one"
    );
}

#[cfg(unix)]
#[test]
fn a_blob_that_does_not_come_across_takes_its_metadata_with_it() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let id = [0x44; 16];
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    picture_at(&phone, PASSPHRASE, id, b"blob bytes");
    phone.ask(&LockVault).unwrap();
    let blob = phone
        .manager
        .paths
        .vault()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(id)));
    fs::set_permissions(&blob, fs::Permissions::from_mode(0o000)).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEW);
    assert_eq!(
        held(&phone, NEW, id),
        (None, false),
        "no metadata without its blob"
    );
    let old_blob = phone.manager.paths.older()[0]
        .vault()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(id)));
    fs::set_permissions(&old_blob, fs::Permissions::from_mode(0o644)).unwrap();
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    assert_eq!(held(&phone, NEW, id), (Some(b"blob bytes".to_vec()), true));
}
