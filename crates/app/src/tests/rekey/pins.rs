//! Pins across a re-key (ADR 0029, 10b): the new generation gets every pin a following device
//! holds (carried from its older folder), Remove-old refuses while a pin is not copied, and a
//! damaged copy in the new generation does not count as present.

use std::collections::BTreeMap;

use wa_api::{LockOthers, LockVault, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::images::open;
use super::{NEW, relock, sync};
use crate::tests::PASSPHRASE;

pub(super) const LIVE: [u8; 16] = [21; 16];
pub(super) const MARKER: [u8; 16] = [22; 16];
pub(super) const NEWER: [u8; 16] = [23; 16];

/// A pin record for `id`: a live pin, a marker, or a state this build does not know.
pub(super) fn record(id: [u8; 16], state: &str) -> Vec<u8> {
    let text = Id::<()>::from_bytes(id).to_string();
    match state {
        "live" => format!(
            r#"{{"state":"live","id":"{text}","map":"00000000000000000000000001","page":"00000000000000000000000002","x":3,"y":4,"created":1,"updated":2,"hue":"red"}}"#
        ),
        "gone" => format!(r#"{{"state":"gone","id":"{text}","deleted":5}}"#),
        _ => format!(r#"{{"state":"archived","id":"{text}","since":9}}"#),
    }
    .into_bytes()
}

/// Writes a pin into the locked-then-open `device`, under the passphrase it opens with.
pub(super) fn pin_on(device: &Device, id: [u8; 16], plain: &[u8]) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    write_new_object(&vault, ObjectKind::Pin, &Id::<()>::from_bytes(id), plain).unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

/// The stored plaintext of pin `id` in the new generation of `device`, if it is there and opens.
pub(super) fn held_in_new(device: &Device, id: [u8; 16]) -> Option<Vec<u8>> {
    device.ask(&LockVault).unwrap();
    let vault = Vault::unlock(
        &device.manager.paths.vault(),
        &secrecy::SecretString::from(NEW.to_owned()),
    )
    .unwrap();
    let plain = read_stored(&vault, ObjectKind::Pin, &Id::<()>::from_bytes(id))
        .unwrap()
        .map(|bytes| bytes.to_vec());
    drop(vault);
    unlock(device, NEW).unwrap();
    plain
}

/// Every pin file of the place's new generation, by vault path, with its bytes.
pub(super) fn place_pins(cloud: &Cloud) -> BTreeMap<String, Vec<u8>> {
    cloud
        .raw()
        .into_iter()
        .filter(|(key, _)| key.starts_with("v3/") && key.contains("/pins/"))
        .collect()
}

/// Removes the pin files of `device`'s current (old) folder, so that only another device can
/// bring them across; the device stays open with the old passphrase.
pub(super) fn drop_local_pins(device: &Device) {
    device.ask(&LockVault).unwrap();
    let dir = device.manager.paths.vault().join("pins");
    std::fs::remove_dir_all(&dir).unwrap();
    unlock(device, PASSPHRASE).unwrap();
}

/// The place's files except the device records, which every round rewrites.
pub(super) fn without_devices(cloud: &Cloud) -> BTreeMap<String, Vec<u8>> {
    cloud
        .raw()
        .into_iter()
        .filter(|(key, _)| !key.contains("/devices/"))
        .collect()
}

/// A device that follows the re-key: one sync, the unlock with the old passphrase that
/// carries it, then the new passphrase, and the rounds that settle it.
pub(super) fn follow(device: &Device, cloud: &Cloud) {
    sync(device, cloud);
    unlock(device, PASSPHRASE).unwrap();
    relock(device, NEW).unwrap();
    sync(device, cloud);
    sync(device, cloud);
}

#[test]
fn a_pin_only_the_phone_held_is_carried_into_the_new_generation() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let live = record(LIVE, "live");
    let marker = record(MARKER, "gone");
    pin_on(&phone, LIVE, &live);
    let newer = record(NEWER, "archived");
    pin_on(&phone, MARKER, &marker);
    pin_on(&phone, NEWER, &newer);
    sync(&phone, &cloud);
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    for (key, _) in cloud.raw() {
        if key.starts_with("v3/") && key.contains("/pins/") {
            cloud.discard_raw(&key);
        }
    }
    let dir = laptop.manager.paths.vault().join("pins");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    confirm(&laptop);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    assert_eq!(
        held_in_new(&phone, LIVE),
        Some(live),
        "live, held in the new generation"
    );
    assert_eq!(
        held_in_new(&phone, MARKER),
        Some(marker),
        "marker, held in the new generation"
    );
    assert_eq!(
        held_in_new(&phone, NEWER),
        Some(newer),
        "newer state, held as it was"
    );
    assert_eq!(
        place_pins(&cloud).len(),
        3,
        "the place holds all three pins"
    );
    laptop.ask(&RemoveOldVault).unwrap();
}

#[test]
fn a_pin_only_in_the_place_old_folder_comes_back_before_remove_old() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let live = record(LIVE, "live");
    pin_on(&phone, LIVE, &live);
    sync(&phone, &cloud);
    let old_before = old_pins(&cloud);
    assert_eq!(old_before.len(), 1, "the place's old folder holds the pin");
    drop_local_pins(&phone);
    laptop.ask(&LockOthers::default()).unwrap();
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    sync(&laptop, &cloud);
    assert_eq!(
        held_in_new(&phone, LIVE),
        Some(live),
        "the pin came back from the place"
    );
    laptop.ask(&RemoveOldVault).unwrap();
    assert_eq!(
        held_in_new(&tablet, LIVE),
        Some(record(LIVE, "live")),
        "nothing lost"
    );
}

/// Every pin file of the place's old (v2) folder, with its bytes.
pub(super) fn old_pins(cloud: &Cloud) -> BTreeMap<String, Vec<u8>> {
    cloud
        .raw()
        .into_iter()
        .filter(|(key, _)| key.starts_with("v2/") && key.contains("/pins/"))
        .collect()
}
