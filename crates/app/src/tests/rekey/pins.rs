//! Pins across a re-key (ADR 0029, 10b): a generation written without pins (as 0.6.1 writes
//! it) gets them back from the device that followed, and Remove-old then removes the old
//! folders with nothing lost.

use wa_api::{LockVault, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::open;
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

const LIVE: [u8; 16] = [21; 16];
const REMOVED: [u8; 16] = [22; 16];

/// A pin record, live or a marker, for `id`.
fn record(id: [u8; 16], state: &str) -> Vec<u8> {
    let text = Id::<()>::from_bytes(id).to_string();
    if state == "live" {
        format!(
            r#"{{"state":"live","id":"{text}","map":"00000000000000000000000001","page":"00000000000000000000000002","x":3,"y":4,"created":1,"updated":2,"hue":"red"}}"#
        )
    } else {
        format!(r#"{{"state":"gone","id":"{text}","deleted":5}}"#)
    }
    .into_bytes()
}

/// Writes a pin into the locked-then-open `device`, under the passphrase it opens with.
fn pin_on(device: &Device, id: [u8; 16], plain: &[u8]) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    write_new_object(&vault, ObjectKind::Pin, &Id::<()>::from_bytes(id), plain).unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

/// The stored pin of `id` in the active (new) generation of `device`, if it is there.
fn held_in_new(device: &Device, id: [u8; 16]) -> Option<Vec<u8>> {
    device.ask(&LockVault).unwrap();
    let vault = Vault::unlock(
        &device.manager.paths.vault(),
        &secrecy::SecretString::from(NEW.to_owned()),
    )
    .unwrap();
    let plain = read_stored(&vault, ObjectKind::Pin, &Id::<()>::from_bytes(id)).unwrap();
    let plain = plain.map(|bytes| bytes.to_vec());
    drop(vault);
    unlock(device, NEW).unwrap();
    plain
}

/// Removes every pin file of the locked `device`'s active generation: the new folder as a
/// generation written by 0.6.1 would hold it.
fn forget_pins_in_new_folder(device: &Device) {
    device.ask(&LockVault).unwrap();
    let dir = device.manager.paths.vault().join("pins");
    std::fs::remove_dir_all(&dir).unwrap();
    unlock(device, NEW).unwrap();
}

#[test]
fn a_generation_without_pins_gets_them_back_from_a_device_that_followed() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    pin_on(&phone, LIVE, &record(LIVE, "live"));
    pin_on(&phone, REMOVED, &record(REMOVED, "gone"));
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    forget_pins_in_new_folder(&laptop);
    let place_pins: Vec<String> = cloud
        .raw()
        .into_keys()
        .filter(|key| key.starts_with("v3/") && key.contains("pins/"))
        .collect();
    for key in &place_pins {
        cloud.discard_raw(key);
    }
    for device in [&phone, &tablet] {
        sync(device, &cloud);
        unlock(device, PASSPHRASE).unwrap();
        relock(device, NEW).unwrap();
        sync(device, &cloud);
        sync(device, &cloud);
    }
    for _ in 0..2 {
        sync(&laptop, &cloud);
    }
    laptop.ask(&RemoveOldVault).unwrap();
    assert_eq!(
        held_in_new(&phone, LIVE),
        Some(record(LIVE, "live")),
        "the live pin is in the new generation, as it was"
    );
    assert_eq!(
        held_in_new(&phone, REMOVED),
        Some(record(REMOVED, "gone")),
        "the marker is in the new generation too"
    );
    assert!(
        cloud
            .raw()
            .keys()
            .any(|key| key.starts_with("v3/") && key.contains("pins/")),
        "the place holds the pins of the new generation"
    );
}
