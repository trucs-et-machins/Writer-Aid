//! Losing pins set aside before Remove-old (ADR 0029, 10b, PR 13a). Each test makes its
//! `RemoveOldVault` calls one at a time and asserts each result exactly.

use std::fs;
use std::path::PathBuf;

use wa_api::{LockVault, RemoveOldVault, SyncPhase};
use wa_domain::Id;
use wa_vault::{ObjectKind, fsx};

use super::super::Device;
use super::super::join::unlock;
use super::super::pin_conflicts::{call, copies, move_pin, settle, shown};
use super::flow::{confirm, start, three};
use super::pins::{LIVE, follow, held_in_new, pin_on, record};
use super::{NEW, sync};
use crate::tests::PASSPHRASE;
use crate::tests::remote::Cloud;

/// Removes the pin files of the place's new generation and of `laptop`'s vault.
fn drop_new_pins(laptop: &Device, cloud: &Cloud) {
    for (key, _) in cloud.raw() {
        if key.starts_with("v3/") && key.contains("/pins/") {
            cloud.discard_raw(&key);
        }
    }
    let pins = laptop.manager.paths.vault().join("pins");
    if pins.exists() {
        fs::remove_dir_all(&pins).unwrap();
    }
}

/// Takes the pin file of `id` out of `laptop`'s vault and returns its bytes.
fn take_pin_file(laptop: &Device, id: &str) -> Vec<u8> {
    let file: PathBuf = laptop.vault_dir().join(format!("pins/{id}.wa"));
    let bytes = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    bytes
}

/// Re-keys the place from `laptop`, with `phone` and `tablet` following, as the other re-key
/// tests do. The pin the phone holds is the one the place carries.
fn rekey(laptop: &Device, phone: &Device, tablet: &Device, cloud: &Cloud) {
    sync(laptop, cloud);
    sync(laptop, cloud);
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(laptop).unwrap();
    drop_new_pins(laptop, cloud);
    confirm(laptop);
    follow(phone, cloud);
    follow(tablet, cloud);
    sync(laptop, cloud);
    sync(laptop, cloud);
}

/// Writes `bytes` as a version set aside in `kept` of `device`.
fn set_aside(device: &Device, id: &str, bytes: &[u8]) {
    let kept = device.manager.paths.kept();
    fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), bytes).unwrap();
}

/// The state of the pin `held_in_new` returns, read from its record.
fn held_state(laptop: &Device) -> String {
    let plain = held_in_new(laptop, LIVE).expect("a pin is held in the new generation");
    let value: serde_json::Value = serde_json::from_slice(&plain).unwrap();
    value["state"].as_str().unwrap().to_owned()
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

/// Older generation, the winner held next to the loser: the loser is set aside in the old
/// generation's `kept`, the winner is the live pin in the vault. Remove-old succeeds on its
/// first call; the held pin is the winner's live record.
#[test]
fn a_losing_pin_set_aside_next_to_a_held_winner_in_the_old_generation_passes_remove_old() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let id = Id::<()>::from_bytes(LIVE).to_string();
    pin_on(&laptop, LIVE, &record(LIVE, "older"));
    let loser = take_pin_file(&laptop, &id);
    pin_on(&laptop, LIVE, &record(LIVE, "live"));
    laptop.ask(&LockVault).unwrap();
    set_aside(&laptop, &id, &loser);
    unlock(&laptop, PASSPHRASE).unwrap();
    rekey(&laptop, &phone, &tablet, &cloud);
    let status = laptop.ask(&RemoveOldVault).unwrap();
    assert!(
        !status.old_folder,
        "the old folder is gone after the first call"
    );
    assert!(laptop.manager.paths.older().is_empty());
    assert_eq!(held_state(&laptop), "live");
}

/// Older generation, the loser as the only copy: no live pin is held next to it, and a sync
/// runs before the re-key starts. The first Remove-old call succeeds and the loser is held
/// in the new generation as the record it was.
#[test]
fn a_losing_pin_set_aside_in_the_old_generation_as_its_only_copy_passes_remove_old() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let id = Id::<()>::from_bytes(LIVE).to_string();
    pin_on(&laptop, LIVE, &record(LIVE, "older"));
    let loser = take_pin_file(&laptop, &id);
    pin_on(&laptop, LIVE, &record(LIVE, "live"));
    take_pin_file(&laptop, &id);
    laptop.ask(&LockVault).unwrap();
    set_aside(&laptop, &id, &loser);
    unlock(&laptop, PASSPHRASE).unwrap();
    sync(&laptop, &cloud);
    rekey(&laptop, &phone, &tablet, &cloud);
    let status = laptop.ask(&RemoveOldVault).unwrap();
    assert!(
        !status.old_folder,
        "the old folder is gone after the first call"
    );
    assert!(laptop.manager.paths.older().is_empty());
    assert_eq!(
        held_state(&laptop),
        "archived",
        "the loser's record, not a live pin"
    );
}

/// This generation, a losing pin set aside before Remove-old: the first call refuses with
/// "sync must work", because the round it runs first does not find the place idle (the pin
/// is not in the cloud's list yet). That round still imports the set-aside pin, so the held
/// pin is the set-aside live record after the refusal; the refused call removes no old folder.
/// One sync later the second call succeeds.
#[test]
fn a_losing_pin_set_aside_in_this_generation_passes_remove_old_after_one_sync() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let id = Id::<()>::from_bytes(LIVE).to_string();
    pin_on(&phone, LIVE, &record(LIVE, "live"));
    sync(&phone, &cloud);
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    drop_new_pins(&laptop, &cloud);
    confirm(&laptop);
    follow(&phone, &cloud);
    follow(&tablet, &cloud);
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    let bytes = new_generation_bytes(&laptop, &id);
    unlock(&laptop, NEW).unwrap();
    set_aside(&laptop, &id, &bytes);
    assert!(
        held_in_new(&laptop, LIVE).is_none(),
        "nothing is held before the first call"
    );
    let refused = laptop.ask(&RemoveOldVault);
    assert_eq!(
        format!("{refused:?}"),
        "Err(Invalid(\"sync must work to remove the old folder\"))"
    );
    assert!(
        !laptop.manager.paths.older().is_empty(),
        "the refused call removed no old folder"
    );
    assert_eq!(
        held_state(&laptop),
        "live",
        "the round imported the set-aside pin"
    );
    let synced = sync(&laptop, &cloud);
    assert_eq!(synced.phase, SyncPhase::Idle);
    assert_eq!(synced.pending, 0);
    let status = laptop.ask(&RemoveOldVault).unwrap();
    assert!(
        !status.old_folder,
        "the old folder is gone after the second call"
    );
    assert!(laptop.manager.paths.older().is_empty());
    assert_eq!(held_state(&laptop), "live");
}

/// A conflict copy made before a re-key comes out of it on every device. The phone's carried
/// pins are on disk after the re-key but reach the open workspace only at its next unlock
/// (`session/follow.rs` carries them with `pins::carry_all`, which does not apply them): the
/// test reopens the phone, as the writer would, and reports that gap in the PR.
#[test]
fn a_conflict_copy_survives_a_rekey_on_every_device() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let page = |kind: &str, title: &str| {
        call(
            &laptop,
            "page.create",
            serde_json::json!({"kind": kind, "title": title, "parent": null, "after": null}),
        )
        .unwrap()
    };
    let (map, spot) = (page("map", "Quay"), page("character", "Maren"));
    let draft = serde_json::json!({"map": map, "page": spot, "x": 10, "y": 10, "label": "Quay"});
    let args = serde_json::json!({"id": null, "base": null, "draft": draft});
    let id = call(&laptop, "pin.save", args)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned();
    settle(&[&laptop, &phone, &tablet]);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&laptop, &phone, &tablet]);
    let before = shown(&laptop, &map);
    assert_eq!(copies(&laptop, &map), 1, "a copy exists before the re-key");
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    rekey(&laptop, &phone, &tablet, &cloud);
    settle(&[&phone, &tablet, &laptop]);
    assert_eq!(
        shown(&laptop, &map),
        before,
        "the laptop shows the same after the re-key"
    );
    phone.ask(&LockVault).unwrap();
    unlock(&phone, NEW).unwrap();
    assert_eq!(
        shown(&phone, &map),
        before,
        "the phone shows the same after the re-key"
    );
}
