//! The map and pin calls in a real session: the first pin asks about older devices, a picture
//! that is not here is refused, and removing always reaches its handler.

use wa_api::{ApiError, MapRemoveImage, MapSetImage, PinDraft, PinRemove, PinSave};
use wa_domain::Id;

use super::Device;

/// A pin's place, on ids that name no page.
fn draft() -> PinDraft {
    PinDraft {
        map: Id::from_bytes([1; 16]),
        page: Id::from_bytes([2; 16]),
        x: 10,
        y: 20,
        label: String::new(),
    }
}

#[test]
fn a_first_pin_asks_about_older_devices_before_any_write() {
    let (device, _words) = Device::created();
    let refused = device.ask(&PinSave {
        id: None,
        base: None,
        draft: draft(),
        anyway: false,
    });
    assert!(
        matches!(&refused, Err(ApiError::OldDevices { devices }) if !devices.is_empty()),
        "{refused:?}"
    );
    assert!(!device.vault_dir().join("pins").exists(), "no pin file");
}

#[test]
fn a_map_that_is_not_here_takes_no_picture() {
    let (device, _words) = Device::created();
    let refused = device.ask(&MapSetImage {
        id: Id::from_bytes([1; 16]),
        base: None,
        image: Id::from_bytes([3; 16]),
    });
    assert_eq!(refused, Err(ApiError::NotFound));
}

#[test]
fn removing_a_pin_and_a_picture_reach_their_handlers() {
    let (device, _words) = Device::created();
    let removed = device.ask(&PinRemove {
        id: Id::from_bytes([4; 16]),
        base: draft(),
    });
    assert_eq!(removed, Err(ApiError::NotFound));
    let unpinned = device.ask(&MapRemoveImage {
        id: Id::from_bytes([1; 16]),
        base: None,
    });
    assert_eq!(unpinned, Err(ApiError::NotFound));
}
