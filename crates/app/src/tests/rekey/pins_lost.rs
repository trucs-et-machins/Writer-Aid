//! Pins written in a generation that lost a rival re-key (ADR 0026, ADR 0029): the laptop
//! re-keys offline from the same generation as the phone, the phone's re-key wins, and the pins
//! the laptop added, moved, removed or had set aside must reach the winner.

use secrecy::SecretString;
use serde_json::{Value, json};
use wa_api::{LockVault, StartRekey, SyncPhase};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, seal_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::lineage::settle;
use super::super::pin_conflicts::{call, move_pin, remove_pin, shown, spots};
use super::super::remote::Cloud;
use super::flow::confirm;
use super::second::{NEWER, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, relock, sync};

/// The passphrase of the laptop's own, losing re-key.
const MINE: &str = "the laptop's own synthetic passphrase";

/// A new page of `kind` on `device`.
fn page(device: &Device, kind: &str, title: &str) -> Value {
    let args = json!({"kind": kind, "title": title, "parent": null, "after": null});
    call(device, "page.create", args).unwrap()
}

/// A new pin at `x`; its id.
fn pin(device: &Device, map: &Value, spot: &Value, x: u64) -> String {
    let draft = json!({"map": map, "page": spot, "x": x, "y": 1, "label": ""});
    let args = json!({"id": null, "base": null, "draft": draft});
    let id = call(device, "pin.save", args).unwrap();
    id.as_str().unwrap().to_owned()
}

/// The laptop re-keys offline and loses to the phone's re-key, after `write` ran on its losing
/// generation; then it follows the winner and settles.
fn lose(cloud: &Cloud, laptop: &Device, phone: &Device, write: impl FnOnce(&Device)) {
    let first = cloud.raw()[FIRST].clone();
    start_again(phone).unwrap();
    confirm(phone);
    let winner = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    let call = StartRekey {
        current: NEW.to_owned(),
        new: MINE.to_owned(),
    };
    laptop.ask(&call).unwrap();
    confirm(laptop);
    write(laptop);
    sync(laptop, cloud);
    cloud.store_raw(FIRST, &winner);
    let stopped = sync(laptop, cloud);
    assert!(
        matches!(stopped.phase, SyncPhase::Error(_)),
        "it must stop: {stopped:?}"
    );
    relock(laptop, NEWER).unwrap();
    for _ in 0..3 {
        sync(laptop, cloud);
        sync(phone, cloud);
    }
}

#[test]
fn pins_added_moved_and_removed_by_the_loser_reach_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let map = page(&laptop, "map", "Quay");
    let spot = page(&laptop, "character", "Maren");
    let moved = pin(&laptop, &map, &spot, 10);
    let removed = pin(&laptop, &map, &spot, 20);
    settle(&[&laptop, &phone]);
    lose(&cloud, &laptop, &phone, |laptop| {
        move_pin(laptop, &map, &moved, 11, 1);
        remove_pin(laptop, &removed);
        pin(laptop, &map, &spot, 30);
    });
    for device in [&laptop, &phone] {
        assert_eq!(spots(&shown(device, &map)), [(11, 1), (30, 1)]);
    }
}

#[test]
fn a_pin_set_aside_in_the_losers_generation_reaches_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let map = page(&laptop, "map", "Quay");
    let spot = page(&laptop, "character", "Maren");
    settle(&[&laptop, &phone]);
    let id = Id::<()>::from_bytes([9; 16]);
    let record = json!({"state": "live", "id": id.to_string(), "map": map, "page": spot,
        "x": 40, "y": 1, "created": 1, "updated": 2});
    lose(&cloud, &laptop, &phone, |laptop| {
        laptop.ask(&LockVault).unwrap();
        let pass = SecretString::from(MINE.to_owned());
        let vault = Vault::unlock(&laptop.manager.paths.vault(), &pass).unwrap();
        let plain = serde_json::to_vec(&record).unwrap();
        let sealed = seal_object(&vault, ObjectKind::Pin, &id, &plain).unwrap();
        let kept = laptop.manager.paths.kept();
        std::fs::create_dir_all(&kept).unwrap();
        wa_vault::fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), &sealed).unwrap();
        drop(vault);
        unlock(laptop, MINE).unwrap();
    });
    for device in [&laptop, &phone] {
        assert_eq!(spots(&shown(device, &map)), [(40, 1)]);
    }
}
