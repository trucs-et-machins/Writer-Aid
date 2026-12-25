//! Copies that come from a set-aside version, that stay put on a later round, or that keep
//! what they do not know, past the pin limit.

use super::*;

/// The laptop moves the pin to 100 and keeps the phone's move to 200, set aside, as a copy. The
/// copy is made once, and survives the next unlock. After the rounds the winner under the
/// pin's id is the phone's 200 (the sync picks it), so the set-aside copy repeats that edit: a
/// finding, not a loss. Nothing merges such copies automatically.
#[test]
fn a_losing_pin_set_aside_on_this_device_becomes_one_copy_exactly_once() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&phone, &map, &id, 200, 200);
    let loser = pin_file_bytes(&phone, &id);
    move_pin(&laptop, &map, &id, 100, 100);
    laptop.ask(&wa_api::LockVault).unwrap();
    let kept = laptop.manager.paths.kept();
    wa_vault::fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), &loser).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    assert_eq!(copies(&laptop, &map), 1, "the loser is kept once");
    laptop.ask(&wa_api::LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    assert_eq!(copies(&laptop, &map), 1, "and not again on the next unlock");
    settle(&[&laptop, &phone]);
    let on_laptop = shown(&laptop, &map);
    assert_eq!(
        on_laptop.len(),
        3,
        "the winner and two copies: {on_laptop:?}"
    );
    assert_eq!(
        copies(&laptop, &map),
        2,
        "the set-aside version and the laptop's move"
    );
    assert_eq!(shown(&phone, &map), on_laptop, "the phone shows the same");
}

#[test]
fn a_copy_left_on_disk_by_an_earlier_round_is_not_written_again() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&laptop, &phone]);
    let copy = copy_of(&laptop, &map);
    laptop.ask(&wa_api::LockVault).unwrap();
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    let before = pin_uploads(&cloud);
    settle(&[&laptop, &phone]);
    assert_eq!(copy_of(&laptop, &map), copy, "the same copy");
    assert_eq!(copies(&laptop, &map), 1, "exactly one copy");
    assert_eq!(pin_uploads(&cloud), before, "nothing written again");
}

#[test]
fn a_copy_is_kept_when_the_map_already_holds_200_pins() {
    let cloud = Cloud::default();
    let (laptop, phone, map, spot) = pair(&cloud);
    let draft = |x: u64| json!({"map": map, "page": spot, "x": x, "y": 1, "label": ""});
    let save = |device: &Device, x: u64| {
        let args = json!({"id": null, "base": null, "draft": draft(x)});
        call(device, "pin.save", args)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    };
    let id = save(&laptop, 0);
    for x in 1..200 {
        save(&laptop, x);
    }
    settle(&[&laptop, &phone]);
    assert_eq!(shown(&phone, &map).len(), 200, "the map is full");
    move_pin(&laptop, &map, &id, 9000, 9000);
    move_pin(&phone, &map, &id, 9100, 9100);
    settle(&[&laptop, &phone]);
    assert_eq!(copies(&laptop, &map), 1, "the copy is kept past the limit");
    assert_eq!(shown(&laptop, &map).len(), 201, "every pin is shown");
    assert_eq!(shown(&phone, &map), shown(&laptop, &map));
}

#[test]
fn a_copy_keeps_the_keys_it_does_not_know() {
    let cloud = Cloud::default();
    let (laptop, phone, map, spot) = pair(&cloud);
    let id = "0123456789abcdefghjkmnpqrs";
    let record = format!(
        r#"{{"state":"live","id":"{id}","map":{map},"page":{spot},"x":10,"y":10,"label":"Quay","created":1,"updated":2,"hue":"red"}}"#
    );
    {
        let mut inner = laptop.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let key = wa_domain::Id::<()>::parse(id).unwrap();
        vault
            .write(wa_vault::ObjectKind::Pin, &key, record.as_bytes())
            .unwrap();
    }
    laptop.ask(&wa_api::LockVault).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    settle(&[&laptop, &phone]);
    move_pin(&laptop, &map, id, 100, 100);
    move_pin(&phone, &map, id, 200, 200);
    settle(&[&laptop, &phone]);
    let raw_copy = shown(&laptop, &map)
        .into_iter()
        .find(|pin| pin.3 && pin.1 == 10)
        .expect("the raw version is kept as a copy");
    assert!(
        stored_text(&laptop, &raw_copy.0).contains(r#""hue":"red""#),
        "the copy keeps its unknown key"
    );
}

#[test]
fn a_set_aside_edit_equal_to_the_held_one_makes_no_copy() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&phone, &map, &id, 150, 150);
    let same = pin_file_bytes(&phone, &id);
    move_pin(&laptop, &map, &id, 150, 150);
    laptop.ask(&wa_api::LockVault).unwrap();
    let kept = laptop.manager.paths.kept();
    wa_vault::fsx::write_atomic(&kept.join(format!("pins-{id}-1.wa")), &same).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    cloud.link(&laptop).unwrap();
    assert_eq!(copies(&laptop, &map), 0, "the same edit is not a copy");
    assert_eq!(shown(&laptop, &map), vec![(id, 150, 150, false)]);
}

/// A pin record on `map` and `spot` at (100, 100) with the unknown key `hue` set to `hue`.
fn record_with(map: &Value, spot: &Value, hue: &str) -> String {
    format!(
        r#"{{"state":"live","id":"0123456789abcdefghjkmnpqrs","map":{map},"page":{spot},"x":100,"y":100,"label":"Quay","created":1,"updated":2,"hue":"{hue}"}}"#
    )
}

/// Writes `plain` as the pin file of `device`, reopens the device and links it to `cloud`.
fn raw_pin(device: &Device, cloud: &Cloud, plain: &str) {
    {
        let mut inner = device.manager.lock();
        let vault = inner.session.unlocked_mut().unwrap().vault();
        let key = wa_domain::Id::<()>::parse("0123456789abcdefghjkmnpqrs").unwrap();
        vault
            .write(wa_vault::ObjectKind::Pin, &key, plain.as_bytes())
            .unwrap();
    }
    device.ask(&wa_api::LockVault).unwrap();
    unlock(device, PASSPHRASE).unwrap();
    cloud.link(device).unwrap();
}

#[test]
fn the_same_pin_with_other_unknown_keys_is_one_copy_and_the_rounds_settle() {
    let cloud = Cloud::default();
    let (laptop, phone, map, spot) = pair(&cloud);
    raw_pin(&laptop, &cloud, &record_with(&map, &spot, "red"));
    raw_pin(&phone, &cloud, &record_with(&map, &spot, "blue"));
    settle(&[&laptop, &phone]);
    let before = pin_uploads(&cloud);
    assert!(before > 0, "the pins were uploaded");
    settle(&[&laptop, &phone]);
    assert_eq!(pin_uploads(&cloud), before, "nothing is written again");
    let on_laptop = shown(&laptop, &map);
    assert_eq!(on_laptop.len(), 2, "the winner and one copy: {on_laptop:?}");
    assert_eq!(copies(&laptop, &map), 1, "one copy");
    assert_eq!(shown(&phone, &map), on_laptop, "the phone shows the same");
    let stored: String = on_laptop
        .iter()
        .map(|pin| stored_text(&laptop, &pin.0))
        .collect();
    assert!(stored.contains(r#""hue":"red""#), "the red key is kept");
    assert!(stored.contains(r#""hue":"blue""#), "the blue key is kept");
}
