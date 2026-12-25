//! A conflict copy the writer dealt with stays dealt with, an edit of one that another device
//! did not see survives, and open copies are counted in the sync status (ADR 0029).

use wa_api::LockVault;

use super::*;

/// Which device uploads its move of the pin first; the other one makes the copy.
#[derive(Clone, Copy, PartialEq, Eq)]
enum First {
    Laptop,
    Phone,
}

/// Both devices move the pin from `first`; the copy reaches the laptop. Answers the copy.
fn moved_twice(cloud: &Cloud, first: First) -> (Device, Device, Value, String, String) {
    let (laptop, phone, map, id) = placed(cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    match first {
        First::Laptop => [&laptop, &phone, &laptop].into_iter().for_each(sync),
        First::Phone => [&phone, &laptop].into_iter().for_each(sync),
    }
    let copy = copy_of(&laptop, &map);
    (laptop, phone, map, id, copy)
}

/// What `map.get` says of pin `id` on `device`.
fn view(device: &Device, map: &Value, id: &str) -> Value {
    let view = call(device, "map.get", json!({"id": map})).unwrap();
    let pins = view["pins"].as_array().unwrap();
    pins.iter().find(|pin| pin["id"] == id).unwrap().clone()
}

/// Writes `sealed` to `local/conflicts/` as a version of pin `id`, and reopens `device`, so
/// that the version is judged again.
fn judged_again(device: &Device, cloud: &Cloud, id: &str, sealed: &[u8]) {
    device.ask(&LockVault).unwrap();
    let kept = device.manager.paths.kept();
    wa_vault::fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), sealed).unwrap();
    unlock(device, PASSPHRASE).unwrap();
    cloud.link(device).unwrap();
}

/// The sealed file of a version of pin `id` at (300, 300) that neither device holds.
fn a_third_version(device: &Device, map: &Value, id: &str) -> Vec<u8> {
    let path = device.vault_dir().join(format!("pins/{id}.wa"));
    let held = std::fs::read(&path).unwrap();
    let page = view(device, map, id)["page"].clone();
    let record = json!({"state": "live", "id": id, "map": map, "page": page,
        "x": 300, "y": 300, "label": "Quay", "created": 1, "updated": 2});
    {
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let key = wa_domain::Id::<()>::parse(id).unwrap();
        let plain = serde_json::to_vec(&record).unwrap();
        vault
            .write(wa_vault::ObjectKind::Pin, &key, &plain)
            .unwrap();
    }
    let third = std::fs::read(&path).unwrap();
    wa_vault::fsx::write_atomic(&path, &held).unwrap();
    third
}

#[test]
fn a_removed_copy_does_not_come_back_in_either_order() {
    for first in [First::Laptop, First::Phone] {
        let cloud = Cloud::default();
        let (laptop, phone, map, _id, copy) = moved_twice(&cloud, first);
        remove_pin(&laptop, &copy);
        settle(&[&laptop, &phone]);
        assert_eq!(copies(&laptop, &map), 0, "nothing flagged");
        assert_eq!(shown(&laptop, &map).len(), 1, "one pin");
        assert_eq!(shown(&phone, &map), shown(&laptop, &map));
    }
}

#[test]
fn a_moved_copy_is_not_made_again_in_either_order() {
    for first in [First::Laptop, First::Phone] {
        let cloud = Cloud::default();
        let (laptop, phone, map, _id, copy) = moved_twice(&cloud, first);
        move_pin(&laptop, &map, &copy, 900, 900);
        settle(&[&laptop, &phone]);
        assert_eq!(copies(&laptop, &map), 0, "nothing flagged");
        assert_eq!(shown(&laptop, &map).len(), 2, "the pin and the moved copy");
        assert_eq!(shown(&phone, &map), shown(&laptop, &map));
    }
}

#[test]
fn a_losing_version_seen_again_after_its_copy_was_dealt_with_makes_no_new_copy() {
    for removed in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone, map, id) = placed(&cloud);
        let third = a_third_version(&laptop, &map, &id);
        judged_again(&laptop, &cloud, &id, &third);
        let copy = copy_of(&laptop, &map);
        assert_eq!(view(&laptop, &map, &copy)["of"], id, "whose copy it is");
        if removed {
            remove_pin(&laptop, &copy);
        } else {
            move_pin(&laptop, &map, &copy, 900, 900);
        }
        judged_again(&laptop, &cloud, &id, &third);
        settle(&[&laptop, &phone]);
        assert_eq!(copies(&laptop, &map), 0, "removed: {removed}");
        assert_eq!(copies(&phone, &map), 0, "removed: {removed}");
    }
}

#[test]
fn an_untouched_copy_made_on_both_devices_goes_with_its_removal() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    let third = a_third_version(&laptop, &map, &id);
    judged_again(&laptop, &cloud, &id, &third);
    judged_again(&phone, &cloud, &id, &third);
    let copy = copy_of(&laptop, &map);
    assert_eq!(copy_of(&phone, &map), copy, "the same id on both");
    remove_pin(&laptop, &copy);
    settle(&[&laptop, &phone]);
    assert_eq!(copies(&laptop, &map), 0, "no copy of the copy");
    assert_eq!(shown(&phone, &map), shown(&laptop, &map));
}

#[test]
fn a_move_of_a_copy_that_its_removal_did_not_see_survives_in_either_order() {
    for first in [First::Laptop, First::Phone] {
        let cloud = Cloud::default();
        let (laptop, phone, map, _id, copy) = moved_twice(&cloud, First::Laptop);
        settle(&[&laptop, &phone]);
        move_pin(&phone, &map, &copy, 900, 900);
        remove_pin(&laptop, &copy);
        match first {
            First::Laptop => settle(&[&laptop, &phone]),
            First::Phone => settle(&[&phone, &laptop]),
        }
        let on_laptop = shown(&laptop, &map);
        assert!(spots(&on_laptop).contains(&(900, 900)), "{on_laptop:?}");
        assert_eq!(shown(&phone, &map), on_laptop, "the phone shows the same");
    }
}

#[test]
fn an_open_copy_counts_until_it_is_saved_unchanged_and_both_devices_settle() {
    let cloud = Cloud::default();
    let (laptop, phone, map, _id, copy) = moved_twice(&cloud, First::Laptop);
    let conflicts = |device: &Device| device.ask(&SyncNow).unwrap().conflicts;
    settle(&[&laptop, &phone]);
    assert_eq!((conflicts(&laptop), conflicts(&phone)), (1, 1));
    let pin = view(&laptop, &map, &copy);
    move_pin(
        &laptop,
        &map,
        &copy,
        pin["x"].as_u64().unwrap(),
        pin["y"].as_u64().unwrap(),
    );
    settle(&[&laptop, &phone]);
    assert_eq!((conflicts(&laptop), conflicts(&phone)), (0, 0));
    assert!(view(&phone, &map, &copy).get("of").is_none(), "of cleared");
    assert_eq!(shown(&phone, &map), shown(&laptop, &map));
    let before = pin_uploads(&cloud);
    settle(&[&laptop, &phone]);
    assert_eq!(pin_uploads(&cloud), before, "nothing written again");
}
