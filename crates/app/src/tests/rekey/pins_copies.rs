//! Conflict copies across a re-key: the copy made before the re-key comes out on every device,
//! a removal that saw a move keeps the pin removed while a move it did not see survives as a
//! copy, in either follow order, and nothing is written again once the rounds settle.

use serde_json::Value;
use wa_api::{LockVault, RemoveOldVault, UnreadableVersions};
use wa_vault::fsx;

use super::super::Device;
use super::super::join::unlock;
use super::super::pin_conflicts::{call, copies, move_pin, pin_uploads, settle, shown};
use super::flow::{confirm, start, three};
use super::pins::follow;
use super::pins_kept::{drop_new_pins, rekey};
use super::sync;
use super::{NEW, relock};
use crate::tests::PASSPHRASE;
use crate::tests::remote::Cloud;

/// A conflict copy made before a re-key comes out of it on every device, as shown at once
/// after the follow, and Remove-old runs with the copy still held.
#[test]
fn a_conflict_copy_survives_a_rekey_on_every_device() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, map, _spot, id) = made(&cloud);
    settle(&[&laptop, &phone, &tablet]);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&laptop, &phone, &tablet]);
    let before = shown(&laptop, &map);
    assert_eq!(copies(&laptop, &map), 1, "a copy exists before the re-key");
    rekey(&laptop, &phone, &tablet, &cloud);
    assert_eq!(
        shown(&phone, &map),
        before,
        "the phone shows the copy at once"
    );
    settle(&[&phone, &tablet, &laptop]);
    assert_eq!(
        shown(&laptop, &map),
        before,
        "the laptop shows the same after the re-key"
    );
    let status = laptop.ask(&RemoveOldVault).unwrap();
    assert!(!status.old_folder, "Remove-old removes the old folder");
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, NEW).unwrap();
    assert_eq!(
        laptop.ask(&UnreadableVersions).unwrap(),
        0,
        "the copy opens after Remove-old"
    );
    assert_eq!(shown(&laptop, &map), before, "and the places are the same");
}

/// Pin X is moved to 200 by the phone, which the laptop sees, then removed by the laptop: that
/// removal saw the move. The tablet moves X to 300 from the original, which the removal did not
/// see. The rounds settle with the tablet's move as the one copy and nothing else shown.
/// Answers the three devices, the map and the id of the pin.
fn removed_and_moved(cloud: &Cloud) -> (Device, Device, Device, Value, String) {
    let (laptop, phone, tablet) = three(cloud);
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
    move_pin(&phone, &map, &id, 200, 200);
    sync(&phone, cloud);
    sync(&laptop, cloud);
    call(&laptop, "pin.remove", serde_json::json!({"id": id})).unwrap();
    sync(&laptop, cloud);
    move_pin(&tablet, &map, &id, 300, 300);
    settle(&[&laptop, &phone, &tablet]);
    assert_eq!(
        spots_of(&laptop, &map),
        vec![(300, 300)],
        "only the unseen move remains"
    );
    (laptop, phone, tablet, map, id)
}

/// The positions shown for `map`, sorted.
fn spots_of(device: &Device, map: &Value) -> Vec<(u64, u64)> {
    super::super::pin_conflicts::spots(&shown(device, map))
}

/// The same re-key as [`rekey`], with the followers taking their turns in the order given.
fn rekey_in_order(laptop: &Device, first: &Device, second: &Device, cloud: &Cloud) {
    sync(laptop, cloud);
    sync(laptop, cloud);
    first.ask(&LockVault).unwrap();
    second.ask(&LockVault).unwrap();
    start(laptop).unwrap();
    drop_new_pins(laptop, cloud);
    confirm(laptop);
    follow(first, cloud);
    follow(second, cloud);
    sync(laptop, cloud);
    sync(laptop, cloud);
}

/// Checks that the removal and the move come out of the re-key the same on all three devices,
/// and that the rounds after it write nothing.
fn check_after_rekey(devices: [&Device; 3], map: &Value, cloud: &Cloud) {
    let before = shown(devices[0], map);
    assert_eq!(
        spots_of(devices[0], map),
        vec![(300, 300)],
        "the seen move stays removed"
    );
    assert_eq!(copies(devices[0], map), 1, "the unseen move is one copy");
    for device in devices {
        assert_eq!(shown(device, map), before, "every device shows the same");
    }
    settle(&devices);
    let uploads = pin_uploads(cloud);
    settle(&devices);
    assert_eq!(pin_uploads(cloud), uploads, "nothing is written again");
}

#[test]
fn a_removal_that_saw_a_move_and_an_unseen_move_survive_a_rekey_when_the_phone_follows_first() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, map, _id) = removed_and_moved(&cloud);
    rekey_in_order(&laptop, &phone, &tablet, &cloud);
    check_after_rekey([&laptop, &phone, &tablet], &map, &cloud);
}

#[test]
fn a_removal_that_saw_a_move_and_an_unseen_move_survive_a_rekey_when_the_tablet_follows_first() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, map, _id) = removed_and_moved(&cloud);
    rekey_in_order(&laptop, &tablet, &phone, &cloud);
    check_after_rekey([&laptop, &phone, &tablet], &map, &cloud);
}

/// Three devices with a pin the laptop made on a map, settled on all of them.
fn made(cloud: &Cloud) -> (Device, Device, Device, Value, Value, String) {
    let (laptop, phone, tablet) = three(cloud);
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
    (laptop, phone, tablet, map, spot, id)
}

/// A pin the new folder holds damaged, with nothing else new to carry, shows at once after the
/// follow: the repair is the only change the carry makes.
#[test]
fn a_pin_repaired_in_the_new_folder_shows_at_once_when_nothing_else_changed() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, map, _spot, id) = made(&cloud);
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    drop_new_pins(&laptop, &cloud);
    confirm(&laptop);
    sync(&phone, &cloud);
    unlock(&phone, PASSPHRASE).unwrap();
    relock(&phone, NEW).unwrap();
    let file = phone.manager.paths.vault().join(format!("pins/{id}.wa"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    fsx::write_atomic(&file, b"not an envelope at all").unwrap();
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    assert_eq!(
        shown(&phone, &map).len(),
        1,
        "the repaired pin shows at once"
    );
}

/// The phone keeps its pin on a map the laptop purges before the re-key. The purge reaches the
/// new folder as a tombstone and the pin is carried from the old one: the carried pin does not
/// show, since its map is gone.
#[test]
fn a_carried_pin_on_a_purged_map_does_not_show() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet, map, spot, _id) = made(&cloud);
    call(&laptop, "page.trash", serde_json::json!({"id": map})).unwrap();
    call(&laptop, "page.purge", serde_json::json!({"id": map})).unwrap();
    sync(&laptop, &cloud);
    phone.ask(&LockVault).unwrap();
    tablet.ask(&LockVault).unwrap();
    start(&laptop).unwrap();
    drop_new_pins(&laptop, &cloud);
    confirm(&laptop);
    sync(&phone, &cloud);
    unlock(&phone, PASSPHRASE).unwrap();
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    sync(&phone, &cloud);
    let on_spot = call(&phone, "pin.on_page", serde_json::json!({"page": spot})).unwrap();
    let pins: usize = on_spot
        .as_array()
        .unwrap()
        .iter()
        .map(|group| group["pins"].as_array().map_or(0, Vec::len))
        .sum();
    assert_eq!(pins, 0, "no pin shows on the purged map");
}
