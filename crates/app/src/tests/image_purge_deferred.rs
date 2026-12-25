//! With sync configured a released picture waits for a round that brings every page, so that
//! a map of another device that names it keeps it. Real sessions on the fake Dropbox.

use wa_api::{ApiError, DisconnectRemote, GetImage, PictureState, SyncNow};

use super::image_purge::{blob_len, image, map, purge, readable, set, shown, store};
use super::image_purge_sync::{pair, rounds};
use super::images_held::relock_and_unlock;
use super::remote::Cloud;

#[test]
fn a_picture_another_devices_map_names_is_kept_when_that_map_arrives_in_the_round() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 30);
    let dock = map(&laptop, "Dock");
    set(&laptop, dock, 30);
    rounds(&laptop, &phone, 2);
    let quay = map(&phone, "Quay");
    set(&phone, quay, 30);
    phone.ask(&SyncNow).unwrap();
    purge(&laptop, dock).unwrap();
    assert!(readable(&laptop, 30), "not purged before a round");
    rounds(&laptop, &phone, 3);
    for device in [&laptop, &phone] {
        assert!(readable(device, 30));
    }
    assert_eq!(shown(&phone, quay), Some(PictureState::Here));
}

#[test]
fn a_released_picture_is_purged_after_the_next_round_also_after_a_lock() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 31);
    let dock = map(&laptop, "Dock");
    set(&laptop, dock, 31);
    rounds(&laptop, &phone, 2);
    purge(&laptop, dock).unwrap();
    relock_and_unlock(&laptop);
    assert!(readable(&laptop, 31), "an unlock waits for a round too");
    // Linking again hands the fake remote back, which a lock drops, and runs a round.
    cloud.link(&laptop).unwrap();
    assert_eq!(
        laptop.ask(&GetImage { id: image(31) }),
        Err(ApiError::PictureRemoved)
    );
    rounds(&laptop, &phone, 1);
    assert_eq!(
        phone.ask(&GetImage { id: image(31) }),
        Err(ApiError::PictureRemoved)
    );
    assert_eq!(blob_len(&phone, 31), Some(0));
}

#[test]
fn a_disconnect_keeps_the_pictures_that_waited_for_a_round() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 32);
    let (dock, pier) = (map(&laptop, "Dock"), map(&laptop, "Pier"));
    set(&laptop, dock, 32);
    rounds(&laptop, &phone, 2);
    purge(&laptop, dock).unwrap();
    laptop.ask(&DisconnectRemote).unwrap();
    purge(&laptop, pier).unwrap();
    relock_and_unlock(&laptop);
    assert!(readable(&laptop, 32), "another device's map may name it");
}
