//! Saves of pins (ADR 0029): the map must be a page of kind `map`, and a base that differs
//! from the held pin is refused, even when the times match.

use wa_api::ApiError;

use super::pins::{draft, map_page, save, spot_page};
use super::{NOW, at, fresh};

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

#[test]
fn a_base_with_the_same_time_but_another_draft_is_refused() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let id = save(&mut ws, map, spot, "a").unwrap();
    let stale = ws.pins().save(
        draft(map, spot, 2, 2, "b"),
        Some(id),
        Some(&draft(map, spot, 1, 1, "b")),
        at(1),
    );
    assert_eq!(stale, Err(ApiError::Conflict), "same time, other draft");
    assert_eq!(ws.pins().get(id).unwrap().label, "a", "nothing changed");
}
