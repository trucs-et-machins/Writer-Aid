//! The map and pin calls in a real session: while the switch is off, a picture or a pin is
//! refused before any write; removing and reading always reach their handlers.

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
fn the_switch_refuses_a_first_pin_before_any_write() {
    let (device, _words) = Device::created();
    let refused = device.ask(&PinSave {
        id: None,
        base: None,
        draft: draft(),
        anyway: false,
    });
    assert!(
        matches!(refused, Err(ApiError::Unsupported(_))),
        "{refused:?}"
    );
}

#[test]
fn the_switch_refuses_a_picture_on_a_map_before_any_write() {
    let (device, _words) = Device::created();
    let refused = device.ask(&MapSetImage {
        id: Id::from_bytes([1; 16]),
        base: None,
        image: Id::from_bytes([3; 16]),
    });
    assert!(
        matches!(refused, Err(ApiError::Unsupported(_))),
        "{refused:?}"
    );
}

#[test]
fn removing_a_pin_and_a_picture_reach_their_handlers_with_the_switch_off() {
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
