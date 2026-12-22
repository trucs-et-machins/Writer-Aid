//! Pins on a map (ADR 0029): saves, refusals, the 200 limit, trash, purges and sweeps,
//! through the workspace's pin rules.

use serde_json::{Value, json};
use wa_api::{ApiError, PageGone, PinRefusal};
use wa_domain::{Extra, PageId, Pin, PinId, PinRecord};

use super::{NOW, Ws, at, call, create, fresh, pid};
use crate::PinDraft;

/// A map page titled `title`: a page of kind `map`, with no picture.
pub(super) fn map_page(ws: &mut Ws, title: &str) -> PageId {
    create(ws, "map", title, &Value::Null);
    pid(ws, title)
}

/// A page titled `title` that a pin can point at.
pub(super) fn spot_page(ws: &mut Ws, title: &str) -> PageId {
    create(ws, "character", title, &Value::Null);
    pid(ws, title)
}

/// A pin as held at `NOW`, with the position 1, 1.
pub(super) fn held(id: PinId, map: PageId, page: PageId, conflict: bool) -> Pin {
    Pin {
        id,
        map,
        page,
        x: 1,
        y: 1,
        label: String::new(),
        conflict,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    }
}

/// A draft at (`x`, `y`) with `label`.
fn draft(map: PageId, page: PageId, x: u32, y: u32, label: &str) -> PinDraft {
    PinDraft {
        map,
        page,
        x,
        y,
        label: label.to_owned(),
    }
}

/// Adds a pin at 1, 1 at `NOW`.
pub(super) fn save(ws: &mut Ws, map: PageId, page: PageId, label: &str) -> Result<PinId, ApiError> {
    ws.pins()
        .save(draft(map, page, 1, 1, label), None, None, NOW)
}

/// A pin id from a number, unique for each `n`.
pub(super) fn pin_n(n: u16) -> PinId {
    let mut bytes = [0; 16];
    bytes[..2].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 1;
    PinId::from_bytes(bytes)
}

/// Sends a page call by name at `NOW`, expecting success.
pub(super) fn page_call(ws: &mut Ws, name: &str, page: PageId) {
    call(ws, name, json!({"id": page})).unwrap();
}

#[test]
fn a_refused_write_changes_nothing_in_memory() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let kept = save(&mut ws, map, spot, "the well").unwrap();
    let before = ws.pins().get(kept).cloned();
    ws.store_mut().refuse = true;
    let edit = ws
        .pins()
        .save(draft(map, spot, 2, 2, "moved"), Some(kept), Some(NOW), NOW);
    assert!(edit.is_err(), "the edit's write is refused");
    assert_eq!(
        ws.pins().get(kept).cloned(),
        before,
        "the held pin is unchanged"
    );
    assert!(
        ws.pins().remove(kept, NOW).is_err(),
        "the removal's write is refused"
    );
    assert!(ws.pins().get(kept).is_some(), "the pin is still held");
    assert!(
        save(&mut ws, map, spot, "new").is_err(),
        "the new pin's write is refused"
    );
    assert_eq!(ws.pins().on_map(map).len(), 1, "no new pin is held");
}

#[test]
fn a_stale_base_is_refused_and_a_save_clears_conflict() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let id = save(&mut ws, map, spot, "a").unwrap();
    let stale = ws
        .pins()
        .save(draft(map, spot, 2, 2, "b"), Some(id), Some(at(-1)), at(1));
    assert_eq!(
        stale,
        Err(ApiError::Conflict),
        "a base that is not the version held"
    );
    assert_eq!(ws.pins().get(id).unwrap().label, "a", "nothing changed");
    let mut copy = held(id, map, spot, true);
    copy.label = "copy".to_owned();
    ws.pins().apply(PinRecord::Live(Box::new(copy)));
    ws.pins()
        .save(draft(map, spot, 3, 3, "kept"), Some(id), Some(NOW), at(2))
        .unwrap();
    let saved = ws.pins().get(id).cloned().unwrap();
    assert!(!saved.conflict, "the save clears conflict");
    assert_eq!(saved.label, "kept");
}

#[test]
fn a_new_pin_is_refused_at_200_but_edits_go_on() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let first = save(&mut ws, map, spot, "").unwrap();
    for _ in 1..200 {
        save(&mut ws, map, spot, "").unwrap();
    }
    assert_eq!(
        save(&mut ws, map, spot, ""),
        Err(ApiError::Pin(PinRefusal::MapFull))
    );
    ws.pins()
        .save(
            draft(map, spot, 9, 9, "moved"),
            Some(first),
            Some(NOW),
            at(1),
        )
        .expect("an edit at the limit works");
}

#[test]
fn a_merged_map_over_200_keeps_every_pin_and_moves_within_it() {
    let mut ws = fresh();
    let (map, other) = (map_page(&mut ws, "Coast"), map_page(&mut ws, "Fen"));
    let spot = spot_page(&mut ws, "Iris");
    for n in 0..201 {
        ws.pins()
            .apply(PinRecord::Live(Box::new(held(pin_n(n), map, spot, false))));
    }
    assert_eq!(ws.pins().on_map(map).len(), 201, "every pin is kept");
    ws.pins()
        .save(
            draft(map, spot, 4, 4, "within"),
            Some(pin_n(0)),
            Some(NOW),
            at(1),
        )
        .expect("a move inside a full map works");
    let mover = save(&mut ws, other, spot, "moving").unwrap();
    let into_full = ws
        .pins()
        .save(draft(map, spot, 3, 3, ""), Some(mover), Some(NOW), at(2));
    assert_eq!(
        into_full,
        Err(ApiError::Pin(PinRefusal::MapFull)),
        "moving in is a new pin"
    );
}

#[test]
fn label_limit_counts_characters_not_bytes() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    save(&mut ws, map, spot, &"é".repeat(80)).expect("80 characters are fine");
    let err = save(&mut ws, map, spot, &"é".repeat(81)).unwrap_err();
    assert_eq!(err, ApiError::Pin(PinRefusal::LabelTooLong));
    assert!(
        !format!("{err} {err:?}").contains('é'),
        "no label in an error"
    );
}

#[test]
fn positions_stop_at_10_000() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let at_corner = ws
        .pins()
        .save(draft(map, spot, 10_000, 10_000, ""), None, None, NOW);
    assert!(at_corner.is_ok(), "10 000 on both axes is inside");
    for (x, y) in [(10_001, 0), (0, 10_001), (70_000, 0)] {
        let err = ws.pins().save(draft(map, spot, x, y, ""), None, None, NOW);
        assert_eq!(
            err,
            Err(ApiError::Pin(PinRefusal::OutsideImage)),
            "{x}, {y}"
        );
    }
}

#[test]
fn page_unavailable_says_not_here_trashed_or_purged() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let unavailable = |gone| Err(ApiError::Pin(PinRefusal::PageUnavailable(gone)));
    let unknown = PageId::from_bytes([5; 16]);
    let not_here = ws
        .pins()
        .save(draft(map, unknown, 1, 1, ""), None, None, NOW);
    assert_eq!(not_here, unavailable(PageGone::NotHere));
    page_call(&mut ws, "page.trash", spot);
    assert_eq!(save(&mut ws, map, spot, ""), unavailable(PageGone::Trashed));
    page_call(&mut ws, "page.purge", spot);
    assert_eq!(save(&mut ws, map, spot, ""), unavailable(PageGone::Purged));
}

#[test]
fn a_pin_can_be_saved_on_a_map_without_a_picture() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    assert!(ws.state.pages[&map].meta.map.is_none(), "no picture");
    save(&mut ws, map, spot, "the well").expect("a map is a page of kind map");
}

#[test]
fn a_page_of_another_kind_is_refused_as_a_map() {
    let mut ws = fresh();
    let (other, spot) = (spot_page(&mut ws, "Maren"), spot_page(&mut ws, "Iris"));
    let err = ws
        .pins()
        .save(draft(other, spot, 1, 1, ""), None, None, NOW);
    assert_eq!(err, Err(ApiError::NotFound), "a character is not a map");
}
