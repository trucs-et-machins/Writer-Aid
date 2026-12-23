//! The rest of the two-device pin conflict tests: removals, copies kept past a limit or a
//! re-key, copies that keep what they do not know.

use super::*;

#[test]
fn both_moved_leaves_two_pins_on_both_devices_when_the_laptop_syncs_first() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    sync(&laptop);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&phone, &laptop]);
    let on_laptop = shown(&laptop, &map);
    assert_eq!(on_laptop.len(), 2, "both places stay: {on_laptop:?}");
    assert_eq!(
        spots(&on_laptop),
        vec![(100, 100), (200, 200)],
        "each move keeps its place"
    );
    assert_eq!(on_laptop.iter().filter(|pin| pin.3).count(), 1, "one copy");
    assert_eq!(shown(&phone, &map), on_laptop, "the phone shows the same");
}

#[test]
fn both_moved_leaves_two_pins_on_both_devices_when_the_phone_syncs_first() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&phone, &map, &id, 200, 200);
    sync(&phone);
    move_pin(&laptop, &map, &id, 100, 100);
    settle(&[&laptop, &phone]);
    let on_laptop = shown(&laptop, &map);
    assert_eq!(on_laptop.len(), 2, "both places stay: {on_laptop:?}");
    assert_eq!(
        spots(&on_laptop),
        vec![(100, 100), (200, 200)],
        "each move keeps its place"
    );
    assert_eq!(on_laptop.iter().filter(|pin| pin.3).count(), 1, "one copy");
    assert_eq!(shown(&phone, &map), on_laptop, "the phone shows the same");
}

#[test]
fn a_move_against_an_unseen_removal_survives_as_a_copy_when_the_mover_syncs_first() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    sync(&laptop);
    remove_pin(&phone, &id);
    settle(&[&phone, &laptop]);
    assert_eq!(
        shown(&laptop, &map),
        vec![(copy_of(&laptop, &map), 100, 100, true)]
    );
    assert_eq!(
        shown(&phone, &map),
        shown(&laptop, &map),
        "the phone shows the same"
    );
}

#[test]
fn a_move_against_an_unseen_removal_survives_as_a_copy_when_the_remover_syncs_first() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    remove_pin(&phone, &id);
    sync(&phone);
    move_pin(&laptop, &map, &id, 100, 100);
    settle(&[&laptop, &phone]);
    assert_eq!(
        shown(&laptop, &map),
        vec![(copy_of(&laptop, &map), 100, 100, true)]
    );
    assert_eq!(
        shown(&phone, &map),
        shown(&laptop, &map),
        "the phone shows the same"
    );
}

#[test]
fn a_removal_after_seeing_the_move_wins_when_the_laptop_syncs_last() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    settle(&[&laptop, &phone]);
    remove_pin(&phone, &id);
    settle(&[&phone, &laptop]);
    assert!(shown(&laptop, &map).is_empty(), "the removal wins");
    assert!(shown(&phone, &map).is_empty(), "the phone shows the same");
}

#[test]
fn a_removal_after_seeing_the_move_wins_when_the_phone_syncs_last() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    settle(&[&laptop, &phone]);
    remove_pin(&phone, &id);
    settle(&[&laptop, &phone]);
    assert!(shown(&laptop, &map).is_empty(), "the removal wins");
    assert!(shown(&phone, &map).is_empty(), "the phone shows the same");
}

#[test]
fn the_same_edit_on_both_devices_makes_no_copy() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 150, 150);
    move_pin_at(&phone, &map, &id, (150, 150), 2_000);
    settle(&[&laptop, &phone]);
    assert_eq!(shown(&laptop, &map), vec![(id, 150, 150, false)]);
    assert_eq!(shown(&phone, &map), shown(&laptop, &map));
}

#[test]
fn three_devices_with_three_moves_end_with_the_same_copies_on_each() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    let (tablet, _tablet_words) = (Device::new(Fence::Dev), ());
    cloud.link(&tablet).unwrap();
    unlock(&tablet, PASSPHRASE).unwrap();
    settle(&[&laptop, &phone, &tablet]);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    move_pin(&tablet, &map, &id, 300, 300);
    settle(&[&laptop, &phone, &tablet]);
    let on_laptop = shown(&laptop, &map);
    assert_eq!(on_laptop.len(), 3, "three places: {on_laptop:?}");
    assert_eq!(spots(&on_laptop), vec![(100, 100), (200, 200), (300, 300)]);
    assert_eq!(shown(&phone, &map), on_laptop);
    assert_eq!(shown(&tablet, &map), on_laptop);
}

#[test]
fn rounds_settle_with_no_upload_after_the_copies_arrive() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    move_pin(&laptop, &map, &id, 100, 100);
    move_pin(&phone, &map, &id, 200, 200);
    settle(&[&laptop, &phone]);
    let before = pin_uploads(&cloud);
    assert!(before > 0, "the pins were uploaded");
    settle(&[&laptop, &phone]);
    assert_eq!(pin_uploads(&cloud), before, "no copy is written again");
}

/// The phone holds the pin open, unlocked, when the laptop removes it and the phone syncs: the
/// removal reaches the open pin and the map shows no pin there.
#[test]
fn a_removal_that_arrives_while_the_phone_holds_the_pin_open_removes_it() {
    let cloud = Cloud::default();
    let (laptop, phone, map, id) = placed(&cloud);
    assert_eq!(shown(&phone, &map).len(), 1, "the phone holds the pin open");
    remove_pin(&laptop, &id);
    sync(&laptop);
    sync(&phone);
    assert!(
        shown(&phone, &map).is_empty(),
        "the open pin goes with the removal"
    );
}
