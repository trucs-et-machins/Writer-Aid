//! A picture purged on one device and seen by another (ADR 0027): both purge at once and
//! converge without further uploads; a map that attaches the picture while the other device
//! purges it shows it removed. Real sessions on the fake Dropbox.

use wa_api::{ApiError, GetImage, PictureState, SyncNow};

use super::image_purge::{blob_len, image, map, purge, set, shown, store};
use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// A laptop and a phone, both linked to `cloud` and unlocked.
fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

/// How many uploads the place has answered so far.
fn puts(cloud: &Cloud) -> usize {
    cloud.log().iter().filter(|(op, _)| op == "put").count()
}

/// Lets both devices sync, `times` times.
fn rounds(laptop: &Device, phone: &Device, times: usize) {
    for _ in 0..times {
        laptop.ask(&SyncNow).unwrap();
        phone.ask(&SyncNow).unwrap();
    }
}

#[test]
fn two_devices_that_purge_one_picture_at_once_converge_without_further_uploads() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 20);
    let page = map(&laptop, "Harbour");
    set(&laptop, page, 20);
    rounds(&laptop, &phone, 2);
    purge(&laptop, page).unwrap();
    purge(&phone, page).unwrap();
    rounds(&laptop, &phone, 3);
    let settled = cloud.files();
    let uploads = puts(&cloud);
    rounds(&laptop, &phone, 1);
    assert_eq!(cloud.files(), settled, "the same files once both agree");
    assert_eq!(puts(&cloud), uploads, "no upload once both agree");
    for device in [&laptop, &phone] {
        assert_eq!(
            device.ask(&GetImage { id: image(20) }),
            Err(ApiError::PictureRemoved)
        );
        assert_eq!(blob_len(device, 20), Some(0), "emptied on each device");
    }
}

#[test]
fn a_map_that_attaches_a_picture_another_device_purges_shows_it_removed() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 21);
    rounds(&laptop, &phone, 2);
    let dock = map(&laptop, "Dock");
    set(&laptop, dock, 21);
    let quay = map(&phone, "Quay");
    set(&phone, quay, 21);
    purge(&laptop, dock).unwrap();
    rounds(&laptop, &phone, 3);
    assert_eq!(shown(&phone, quay), Some(PictureState::Removed));
    assert_eq!(
        phone.ask(&GetImage { id: image(21) }),
        Err(ApiError::PictureRemoved)
    );
    assert!(no_copy_kept(&phone), "the removal replaces the picture");
}

/// Whether nothing is kept beside the vault on `device`: no copy of a replaced picture.
fn no_copy_kept(device: &Device) -> bool {
    let kept = device.manager.paths.kept();
    !kept.exists() || std::fs::read_dir(kept).unwrap().next().is_none()
}
