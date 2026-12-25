//! Pins and purges (ADR 0029): a purged page or map marks its pins, a sweep takes the late
//! ones, and trash writes nothing.

use wa_domain::{PageId, PinId, PinRecord};

use super::pins::{held, map_page, page_call, pin_n, save, spot_page};
use super::{at, fresh};

#[test]
fn purge_marks_plain_pins_but_never_a_conflict_copy() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let plain = save(&mut ws, map, spot, "").unwrap();
    let copy = PinId::from_bytes([42; 16]);
    ws.pins()
        .apply(PinRecord::Live(Box::new(held(copy, map, spot, true))));
    page_call(&mut ws, "page.trash", spot);
    page_call(&mut ws, "page.purge", spot);
    assert!(
        ws.store().pin_tombstones.contains_key(&plain),
        "the plain pin is marked"
    );
    assert!(
        !ws.store().pin_tombstones.contains_key(&copy),
        "the copy is not marked"
    );
    assert!(ws.pins().get(copy).is_some(), "the copy stays held");
    assert_eq!(ws.pins().flagged(), 1, "the copy counts as a conflict");
}

#[test]
fn purge_of_a_map_marks_its_pins() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Fen"), spot_page(&mut ws, "Iris"));
    let on_map = save(&mut ws, map, spot, "").unwrap();
    page_call(&mut ws, "page.trash", map);
    assert!(
        ws.store().pin_tombstones.is_empty(),
        "trash alone marks nothing"
    );
    page_call(&mut ws, "page.purge", map);
    assert!(
        ws.store().pin_tombstones.contains_key(&on_map),
        "the map's pin is marked"
    );
}

#[test]
fn sweep_marks_late_pins_but_never_a_conflict_copy() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    page_call(&mut ws, "page.trash", spot);
    page_call(&mut ws, "page.purge", spot);
    let late = pin_n(1);
    let late_copy = pin_n(2);
    ws.pins()
        .apply(PinRecord::Live(Box::new(held(late, map, spot, false))));
    ws.pins()
        .apply(PinRecord::Live(Box::new(held(late_copy, map, spot, true))));
    assert_eq!(
        ws.pins().sweep(at(1)).unwrap(),
        1,
        "only the plain pin is swept"
    );
    assert!(ws.store().pin_tombstones.contains_key(&late));
    assert!(ws.pins().get(late_copy).is_some(), "the copy is kept");
}

#[test]
fn trash_writes_no_pin_and_restore_shows_the_pin_again() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let kept = save(&mut ws, map, spot, "").unwrap();
    let (pins, markers) = (ws.store().pins.clone(), ws.store().pin_tombstones.clone());
    page_call(&mut ws, "page.trash", spot);
    assert!(
        !ws.pins().shown(kept),
        "hidden while its page is in the trash"
    );
    assert_eq!(ws.store().pins, pins, "no pin file is written");
    assert_eq!(ws.store().pin_tombstones, markers, "no marker is written");
    page_call(&mut ws, "page.restore", spot);
    assert!(ws.pins().shown(kept), "shown again after the restore");
}

#[test]
fn a_pin_whose_page_or_map_has_not_arrived_is_never_swept() {
    let mut ws = fresh();
    let map = map_page(&mut ws, "Coast");
    let unknown = PageId::from_bytes([7; 16]);
    ws.pins().apply(PinRecord::Live(Box::new(held(
        pin_n(1),
        map,
        unknown,
        false,
    ))));
    ws.pins().apply(PinRecord::Live(Box::new(held(
        pin_n(2),
        unknown,
        map,
        false,
    ))));
    assert_eq!(ws.pins().sweep(at(1)).unwrap(), 0, "nothing is marked");
    assert!(ws.pins().get(pin_n(1)).is_some() && ws.pins().get(pin_n(2)).is_some());
    assert!(ws.store().pin_tombstones.is_empty(), "no marker is written");
}

#[test]
fn a_refused_marker_keeps_the_pin_and_the_sweep_writes_it() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let kept = save(&mut ws, map, spot, "").unwrap();
    ws.store_mut().refuse_pins.insert(kept);
    page_call(&mut ws, "page.trash", spot);
    page_call(&mut ws, "page.purge", spot);
    assert!(ws.pins().get(kept).is_some(), "the pin stays held");
    assert!(ws.store().pins.contains_key(&kept), "and stored");
    assert!(
        !ws.store().pin_tombstones.contains_key(&kept),
        "no marker yet"
    );
    ws.store_mut().refuse_pins.remove(&kept);
    assert_eq!(
        ws.pins().sweep(at(1)).unwrap(),
        1,
        "the sweep writes the marker"
    );
    assert!(ws.store().pin_tombstones.contains_key(&kept));
}
