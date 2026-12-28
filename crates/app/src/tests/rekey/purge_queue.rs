//! Pictures waiting for a purge when the vault is re-keyed (WB-71): the wait goes on in the new
//! key generation, so a removed picture goes on every device.

use wa_api::{ApiError, GetImage, PurgePage, SyncNow, TrashPage};

use super::super::image_purge::{blob_len, image, map, purge, readable, set, store};
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::{NEW, relock, sync};
use crate::attachments::queue::{FILE, PurgeQueue};

#[test]
fn a_picture_released_offline_is_purged_after_its_device_follows() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    store(&phone, 41);
    let dock = map(&phone, "Dock");
    set(&phone, dock, 41);
    for device in [&phone, &laptop, &tablet] {
        sync(device, &cloud);
    }
    cloud.cut_after(0);
    purge(&phone, dock).unwrap();
    cloud.heal();
    assert!(readable(&phone, 41), "it waits for a round");
    start(&laptop).unwrap();
    confirm(&laptop);
    phone.ask(&SyncNow).unwrap();
    relock(&phone, NEW).unwrap();
    for _ in 0..3 {
        sync(&phone, &cloud);
        sync(&laptop, &cloud);
    }
    let gone = Err(ApiError::PictureRemoved);
    for device in [&phone, &laptop] {
        assert_eq!(device.ask(&GetImage { id: image(41) }), gone);
        assert_eq!(blob_len(device, 41), Some(0), "its space is free");
    }
}

#[test]
fn the_wait_moves_with_the_device_that_rekeys() {
    let (device, _words) = super::super::Device::created();
    store(&device, 42);
    let old = device.manager.paths.local().join(FILE);
    PurgeQueue::load(old).add([*image(42).as_bytes()]);
    start(&device).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(42) }),
        Err(ApiError::PictureRemoved),
        "purged at the unlock of the new generation"
    );
}

/// A round purges what waited, which is itself a write: the re-key sends it and goes on.
#[test]
fn a_purge_in_the_last_round_does_not_stop_the_rekey() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = three(&cloud);
    store(&laptop, 43);
    let dock = map(&laptop, "Dock");
    set(&laptop, dock, 43);
    sync(&laptop, &cloud);
    laptop.ask(&TrashPage { id: dock }).unwrap();
    laptop
        .ask(&PurgePage {
            id: dock,
            seen: None,
        })
        .unwrap();
    start(&laptop).unwrap();
    assert_eq!(
        laptop.ask(&GetImage { id: image(43) }),
        Err(ApiError::PictureRemoved)
    );
}
