//! A picture carried into the new folder while a session is open is held by that session
//! without a new unlock (ADR 0027).

use super::super::remote::Cloud;
use super::images::rekeyed;

/// How many picture records the open session of `device` holds.
fn held(device: &super::super::Device) -> usize {
    let mut inner = device.manager.lock();
    inner.session.unlocked_mut().unwrap().images.len()
}

#[test]
fn a_picture_carried_into_an_open_session_is_held_without_a_new_unlock() {
    let cloud = Cloud::default();
    let (_laptop, phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    assert_eq!(held(&phone), 1);
}
