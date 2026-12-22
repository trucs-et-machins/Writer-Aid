//! The edges of a purge (ADR 0027, ADR 0029): a crash between the marker and the emptying, a
//! snapshot of a removed picture, and a picture replaced by another.

use wa_api::{
    ApiError, GetImage, LockVault, MapRemoveImage, MapSetImage, RestoreSnapshot, TakeSnapshot,
};

use super::Device;
use super::image_purge::{blob_len, image, inner, map, readable, set, shown, store};
use super::images_held::{file, gone, relock_and_unlock};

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
