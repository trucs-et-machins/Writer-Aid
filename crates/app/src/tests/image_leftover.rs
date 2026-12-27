//! A picture imported and not set on its map when the vault locks (WB-74): it is purged after
//! the next unlock, with sync only once a round succeeded, and never while a map may take it.

use wa_api::{ApiError, DiscardImage, GetImage, ImageId, MapSetImage, SyncNow};
use wa_domain::PageId;

use super::Device;
use super::image_import::import_now;
use super::image_purge::{image, inner, map, store};
use super::images_held::relock_and_unlock;
use super::remote::Cloud;

/// Sets `picture` on `page`, which had none.
fn set_on(device: &Device, page: PageId, picture: ImageId) {
    let call = MapSetImage {
        id: page,
        base: None,
        image: picture,
    };
    inner(device, &call).unwrap();
}

/// What a read of `picture` answers, without its bytes.
fn read(device: &Device, picture: ImageId) -> Result<(), ApiError> {
    device.ask(&GetImage { id: picture }).map(|_data| ())
}

#[test]
fn a_picture_no_map_took_before_the_lock_is_gone_after_the_unlock() {
    let (device, _words) = super::image_gate::created_current();
    let left = import_now(&device).id;
    assert_eq!(read(&device, left), Ok(()), "here until the lock");
    relock_and_unlock(&device);
    assert_eq!(read(&device, left), Err(ApiError::PictureRemoved));
}

#[test]
fn a_picture_a_map_took_stays_across_locks() {
    let (device, _words) = super::image_gate::created_current();
    let page = map(&device, "Harbour");
    let used = import_now(&device).id;
    set_on(&device, page, used);
    for _ in 0..2 {
        relock_and_unlock(&device);
        assert_eq!(read(&device, used), Ok(()));
    }
}

#[test]
fn another_pictures_purge_leaves_the_one_about_to_be_set() {
    let (device, _words) = super::image_gate::created_current();
    let page = map(&device, "Harbour");
    let coming = import_now(&device).id;
    store(&device, 60);
    inner(&device, &DiscardImage { id: image(60) }).unwrap();
    assert_eq!(read(&device, image(60)), Err(ApiError::PictureRemoved));
    set_on(&device, page, coming);
    assert_eq!(read(&device, coming), Ok(()));
}

#[test]
fn with_sync_a_leftover_goes_only_after_a_round_that_follows_the_unlock() {
    let cloud = Cloud::default();
    let (device, _words) = super::image_gate::created_current();
    cloud.link(&device).unwrap();
    let left = import_now(&device).id;
    device.ask(&SyncNow).unwrap();
    assert_eq!(read(&device, left), Ok(()), "a round before the lock");
    relock_and_unlock(&device);
    assert_eq!(read(&device, left), Ok(()), "another map may name it");
    cloud.link(&device).unwrap();
    assert_eq!(read(&device, left), Err(ApiError::PictureRemoved));
}
