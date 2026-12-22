//! Pin records travel like relationships (ADR 0029): a record this build reads is kept as it
//! arrived, one with values out of range or an unknown state is kept byte for byte, and a
//! marker reaches the other device. Nothing here creates a pin.

use wa_api::SyncNow;
use wa_domain::Id;
use wa_vault::ObjectKind;

use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

const PIN: &str = "0123456789abcdefghjkmnpqrs";

/// A pin written by a newer or an odd build: position 10 001, a label past 80 characters,
/// and a key this build does not know.
const ODD: &str = r#"{"state":"live","id":"0123456789abcdefghjkmnpqrs","map":"00000000000000000000000001",
    "page":"00000000000000000000000002","x":10001,"y":7500,
    "label":"a label that is longer than eighty characters, kept exactly as it arrived here",
    "created":1,"updated":2,"hue":"red"}"#;

const MARKER: &str = r#"{"state":"gone","id":"0123456789abcdefghjkmnpqrs","deleted":5}"#;

const LATER: &str =
    r#"{"state":"later","id":"0123456789abcdefghjkmnpqrs","map":"00000000000000000000000001"}"#;

/// The laptop made the demo vault; the phone joined it.
fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn rounds(devices: &[&Device]) {
    for _ in 0..2 {
        for device in devices {
            device.ask(&SyncNow).unwrap();
        }
    }
}

fn write_raw(device: &Device, plain: &str) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(PIN).unwrap();
    vault.write(ObjectKind::Pin, &id, plain.as_bytes()).unwrap();
}

fn read_raw(device: &Device) -> Vec<u8> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(PIN).unwrap();
    let bytes = vault.read(ObjectKind::Pin, &id).unwrap();
    bytes.expect("a pin file").to_vec()
}

#[test]
fn an_odd_pin_reaches_the_other_device_as_it_was_written() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, ODD);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), ODD.as_bytes(), "kept whole");
    assert!(cloud.files().keys().any(|path| path.starts_with("pins/")));
}

#[test]
fn a_pin_in_a_state_this_build_does_not_know_reaches_the_other_device_unchanged() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, LATER);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), LATER.as_bytes(), "kept");
}

#[test]
fn a_marker_reaches_the_other_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, MARKER);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), MARKER.as_bytes());
}
