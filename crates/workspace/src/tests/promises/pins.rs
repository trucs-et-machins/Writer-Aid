//! Pins that lost a conflict, the count of open ones, and moving a pin whose page is away.

use wa_api::{ApiError, PageGone, PinRefusal};

use crate::tests::pins::{draft, map_page, page_call, pin_n, save, spot_page};
use crate::tests::{at, fresh};

#[test]
fn a_pin_that_lost_a_conflict_is_kept_beside_the_original_and_counted() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let original = save(&mut ws, map, spot, "the well").unwrap();
    let held = ws.pins().get(original).cloned().unwrap();
    assert_eq!(ws.pins().flagged(), 0, "no copies yet");
    let mut theirs = held.clone();
    theirs.label = "their well".to_owned();
    for n in [1, 2] {
        let added = ws.pins().add_copy(pin_n(n), theirs.clone(), at(5));
        assert!(added.unwrap(), "a new copy");
    }
    assert!(!ws.pins().add_copy(pin_n(1), held.clone(), at(6)).unwrap());
    assert_eq!(ws.pins().flagged(), 2, "both to settle");
    let copy = &ws.store().pins[&pin_n(1)];
    assert_eq!((copy.id, copy.conflict), (pin_n(1), true));
    assert_eq!((copy.created, copy.updated), (at(5), at(5)), "made now");
    assert_eq!((copy.label.as_str(), copy.page), ("their well", spot));
    assert_eq!(
        ws.store().pins[&original],
        held,
        "the original is as it was"
    );
}

#[test]
fn debug_output_counts_pins_and_never_shows_their_labels() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    for label in ["the well", "the boat"] {
        save(&mut ws, map, spot, label).unwrap();
    }
    assert_eq!(format!("{:?}", ws.pins()), "Pins { count: 2 }");
}

#[test]
fn a_pin_whose_page_is_in_the_trash_can_be_moved_but_not_pointed_at_another_such_page() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let gone = spot_page(&mut ws, "Maren");
    let pin = save(&mut ws, map, spot, "").unwrap();
    page_call(&mut ws, "page.trash", spot);
    page_call(&mut ws, "page.trash", gone);
    let (seen, moved) = (draft(map, spot, 1, 1, ""), draft(map, spot, 7, 8, ""));
    let saved = ws.pins().save(moved.clone(), Some(pin), Some(&seen), at(1));
    assert_eq!(saved, Ok(pin), "still on the same page");
    let held = ws.pins().get(pin).cloned().unwrap();
    assert_eq!((held.x, held.y, held.page), (7, 8, spot));
    let refused = ws
        .pins()
        .save(draft(map, gone, 7, 8, ""), Some(pin), Some(&moved), at(2));
    let trashed = PinRefusal::PageUnavailable(PageGone::Trashed);
    assert_eq!(refused, Err(ApiError::Pin(trashed)));
}

#[test]
fn a_pin_that_can_no_longer_be_read_leaves_the_map_but_its_file_is_not_touched() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let pin = save(&mut ws, map, spot, "").unwrap();
    let writes = ws.store().writes;
    ws.pins().forget(pin);
    assert_eq!(ws.pins().get(pin), None);
    assert!(ws.pins().on_map(map).is_empty(), "off the map");
    assert_eq!(ws.store().writes, writes, "nothing is written over it");
}

#[test]
fn a_removed_pin_that_came_back_is_removed_again_for_every_device() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let pin = save(&mut ws, map, spot, "").unwrap();
    ws.pins().bury(pin, at(5)).unwrap();
    assert_eq!(ws.pins().get(pin), None, "off the map");
    let marker = &ws.store().pin_tombstones[&pin];
    assert_eq!((marker.id, marker.deleted), (pin, at(5)), "for the others");
    assert!(!ws.store().pins.contains_key(&pin), "in place of the pin");
}
