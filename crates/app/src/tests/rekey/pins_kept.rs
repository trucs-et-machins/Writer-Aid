//! A losing pin set aside in this generation before Remove-old (ADR 0029, 10b, PR 13a): the sync
//! round that Remove-old runs first imports it, so it does not block Remove-old.

use std::fs;

use wa_api::{LockVault, RemoveOldVault};
use wa_domain::Id;
use wa_vault::{ObjectKind, fsx};

use super::super::Device;
use super::super::join::unlock;
use super::flow::{confirm, start, three};
use super::pins::{LIVE, follow, held_in_new, pin_on, record};
use super::{NEW, sync};
use crate::tests::remote::Cloud;

/// Re-keys the place from `laptop`, as the other re-key tests do. The pin is written and synced
/// on the phone; answers the laptop, the cloud, the pin's sealed bytes and its id text.
fn rekeyed() -> (Cloud, Device, Vec<u8>, String) {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    pin_on(&phone, LIVE, &record(LIVE, "live"));
    let id = Id::<()>::from_bytes(LIVE).to_string();
    sync(&phone, &cloud);
    let bytes = fs::read(phone.vault_dir().join(format!("pins/{id}.wa"))).unwrap();
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    for (key, _) in cloud.raw() {
        if key.starts_with("v3/") && key.contains("/pins/") {
            cloud.discard_raw(&key);
        }
    }
    let pins = laptop.manager.paths.vault().join("pins");
    if pins.exists() {
        fs::remove_dir_all(&pins).unwrap();
    }
    confirm(&laptop);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    for (key, _) in cloud.raw() {
        if key.starts_with("v3/") && key.contains("/pins/") {
            cloud.discard_raw(&key);
        }
    }
    if pins.exists() {
        fs::remove_dir_all(&pins).unwrap();
    }
    (cloud, laptop, bytes, id)
}

/// Runs Remove-old; when the pin is not on the place yet it may refuse, so the laptop syncs and
/// runs it again, which must then go through.
fn remove_old_settles(laptop: &Device, cloud: &Cloud) {
    if laptop.ask(&RemoveOldVault).is_err() {
        sync(laptop, cloud);
        sync(laptop, cloud);
        laptop.ask(&RemoveOldVault).unwrap();
    }
}

/// Writes the pin in the new generation of `device`, takes its bytes (sealed with the new key)
/// and leaves nothing in the vault.
fn new_generation_bytes(device: &Device, id: &str) -> Vec<u8> {
    unlock(device, NEW).unwrap();
    let file = device.vault_dir().join(format!("pins/{id}.wa"));
    {
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let key = Id::<()>::parse(id).unwrap();
        vault
            .write(ObjectKind::Pin, &key, &record(LIVE, "live"))
            .unwrap();
    }
    let bytes = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    device.ask(&LockVault).unwrap();
    bytes
}

#[test]
fn a_losing_pin_set_aside_in_this_generation_does_not_block_remove_old() {
    let (cloud, laptop, _bytes, id) = rekeyed();
    let bytes = new_generation_bytes(&laptop, &id);
    unlock(&laptop, NEW).unwrap();
    let kept = laptop.manager.paths.kept();
    fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), &bytes).unwrap();
    remove_old_settles(&laptop, &cloud);
    let plain = held_in_new(&laptop, LIVE).expect("the pin is held in the new generation");
    let value: serde_json::Value = serde_json::from_slice(&plain).unwrap();
    assert_eq!(value["state"], "live", "and it opens as a live pin");
}
