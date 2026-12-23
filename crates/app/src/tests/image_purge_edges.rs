//! The edges of a purge (ADR 0027, ADR 0029): a crash between the marker and the emptying, a
//! snapshot of a removed picture, and a picture replaced by another.

use std::fs;

use wa_api::{
    ApiError, GetImage, LockVault, MapRemoveImage, MapSetImage, RestoreSnapshot, TakeSnapshot,
};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, write_new_object};

use super::Device;
use super::image_purge::{blob_len, image, inner, map, purge, readable, set, shown, store};
use super::images_held::{file, gone, relock_and_unlock};

/// The file of blob `n` in the vault folder.
fn blob_path(vault: &Vault, n: u8) -> std::path::PathBuf {
    vault
        .dir()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes([n; 16])))
}

/// Puts a folder where blob `n` is, so that emptying it fails after its marker is written.
fn block_blob(device: &Device, n: u8) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let path = blob_path(open.vault(), n);
    fs::remove_file(&path).unwrap();
    fs::create_dir_all(&path).unwrap();
}

/// Takes the folder away and writes blob `n` again, as a sealed picture.
fn restore_blob(device: &Device, n: u8) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let path = blob_path(open.vault(), n);
    fs::remove_dir(&path).unwrap();
    write_new_object(
        open.vault(),
        ObjectKind::Blob,
        &Id::<()>::from_bytes([n; 16]),
        b"restored picture",
    )
    .unwrap();
}

#[test]
fn a_marker_written_before_a_failed_emptying_shows_removed_at_once_and_is_retried() {
    let (device, _words) = Device::created();
    store(&device, 20);
    store(&device, 21);
    let page = map(&device, "Stuck");
    set(&device, page, 20);
    block_blob(&device, 20);
    let swap = MapSetImage {
        id: page,
        base: Some(image(20)),
        image: image(21),
    };
    inner(&device, &swap).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(20) }),
        Err(ApiError::PictureRemoved),
        "the marker is on disk, so the picture is removed at once"
    );
    let other = map(&device, "Other");
    assert_eq!(
        inner(
            &device,
            &MapSetImage {
                id: other,
                base: None,
                image: image(20),
            },
        )
        .err(),
        Some(ApiError::PictureRemoved),
        "a removed picture cannot be attached again, though its blob still waits"
    );
    restore_blob(&device, 20);
    purge(&device, other).unwrap();
    assert_eq!(
        blob_len(&device, 20),
        Some(0),
        "the next purge call retries it"
    );
}

#[test]
fn a_crash_between_the_marker_and_the_emptying_is_finished_at_the_next_unlock() {
    let (device, _words) = Device::created();
    store(&device, 8);
    file(&device, [8; 16], &gone([8; 16]));
    relock_and_unlock(&device);
    assert_eq!(blob_len(&device, 8), Some(0), "emptied at the unlock");
    relock_and_unlock(&device);
    assert_eq!(blob_len(&device, 8), Some(0), "a repeat changes nothing");
    device.ask(&LockVault).unwrap();
}

#[test]
fn a_snapshot_of_a_removed_picture_restores_without_error_and_without_the_picture() {
    let (device, _words) = Device::created();
    store(&device, 12);
    let page = map(&device, "Snapshot");
    set(&device, page, 12);
    let snapshot = device
        .ask(&TakeSnapshot {
            id: page,
            label: "before".to_owned(),
        })
        .unwrap();
    let remove = MapRemoveImage {
        id: page,
        base: Some(image(12)),
    };
    inner(&device, &remove).unwrap();
    device.ask(&RestoreSnapshot { snapshot }).unwrap();
    assert_eq!(
        shown(&device, page),
        None,
        "restore brings back the text only"
    );
    assert_eq!(
        device.ask(&GetImage { id: image(12) }),
        Err(ApiError::PictureRemoved)
    );
}

#[test]
fn a_replaced_picture_is_purged_when_no_map_uses_it_any_longer() {
    let (device, _words) = Device::created();
    store(&device, 10);
    store(&device, 11);
    let page = map(&device, "Replaced");
    set(&device, page, 10);
    let swap = MapSetImage {
        id: page,
        base: Some(image(10)),
        image: image(11),
    };
    inner(&device, &swap).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(10) }),
        Err(ApiError::PictureRemoved)
    );
    assert!(readable(&device, 11));
}
