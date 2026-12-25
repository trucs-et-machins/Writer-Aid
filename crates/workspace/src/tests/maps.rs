//! Map and pin calls through [`Workspace::handle`] (ADR 0029): JSON names and shapes, the
//! picture rules, the base checks, trashed maps, and refusals that name no writing.

use serde_json::{Value, json};
use wa_api::{ApiError, PageGone, PictureState, PinRefusal};
use wa_domain::{Id, ImageId, PageId};

use super::pins::{draft, save};
use super::{Ws, call, create, fresh, ok, pid};
use crate::PictureFact;

/// A map titled `title`, with no picture, and a character to pin.
fn map_and_spot(ws: &mut Ws, title: &str) -> (PageId, PageId) {
    create(ws, "map", title, &Value::Null);
    create(ws, "character", "Maren", &Value::Null);
    (pid(ws, title), pid(ws, "Maren"))
}

/// The picture `n` as a stable id.
fn image(n: u8) -> ImageId {
    Id::from_bytes([n; 16])
}

/// Tells the workspace that `picture` is here, 1200 by 800.
fn here(ws: &mut Ws, picture: ImageId) {
    ws.set_pictures([(
        picture,
        PictureFact {
            state: PictureState::Here,
            width: 1200,
            height: 800,
        },
    )]);
}

#[test]
fn map_and_pin_calls_use_the_contract_names_and_shapes() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Harbour");
    let list = ok(&mut ws, "map.list", Value::Null);
    assert_eq!(list[0]["title"], "Harbour");
    assert_eq!(list[0]["pins"], 0);
    assert!(list[0].get("picture").is_none(), "no picture, no key");
    let view = ok(&mut ws, "map.get", json!({"id": map}));
    assert!(view.get("picture").is_none());
    assert_eq!(view["pins"], json!([]));
    let saved = ok(
        &mut ws,
        "pin.save",
        json!({"draft": {"map": map, "page": spot, "x": 5, "y": 6, "label": "Boat"}}),
    );
    let pin_id: Value = saved;
    let on_page = ok(&mut ws, "pin.on_page", json!({"page": spot}));
    assert_eq!(on_page[0]["mapTitle"], "Harbour");
    assert_eq!(on_page[0]["pins"][0]["label"], "Boat");
    assert_eq!(on_page[0]["pins"][0]["id"], pin_id);
    let shown = ok(&mut ws, "map.get", json!({"id": map}));
    assert_eq!(shown["pins"][0]["pageTitle"], "Maren");
    assert!(shown["pins"][0].get("gone").is_none(), "the page is here");
    assert_eq!(shown["pins"][0]["conflict"], false);
}

#[test]
fn a_picture_is_set_only_when_it_is_here_and_the_base_is_the_one_seen() {
    let mut ws = fresh();
    let (map, _spot) = map_and_spot(&mut ws, "Harbour");
    let picture = image(9);
    let not_here = call(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": null, "image": picture}),
    );
    assert_eq!(not_here, Err(ApiError::PictureNotHere));
    here(&mut ws, picture);
    let stale = call(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": picture, "image": picture}),
    );
    assert_eq!(stale, Err(ApiError::Conflict));
    ok(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": null, "image": picture}),
    );
    let view = ok(&mut ws, "map.get", json!({"id": map}));
    assert_eq!(view["picture"]["state"], "here");
    assert_eq!(view["picture"]["width"], 1200);
    assert_eq!(view["picture"]["height"], 800);
    let listed = ok(&mut ws, "map.list", Value::Null);
    assert_eq!(listed[0]["picture"], "here");
}

#[test]
fn removing_a_picture_keeps_the_pins_and_checks_the_base() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Harbour");
    let picture = image(9);
    here(&mut ws, picture);
    ok(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": null, "image": picture}),
    );
    save(&mut ws, map, spot, "Boat").unwrap();
    let stale = call(
        &mut ws,
        "map.remove_image",
        json!({"id": map, "base": null}),
    );
    assert_eq!(stale, Err(ApiError::Conflict));
    ok(
        &mut ws,
        "map.remove_image",
        json!({"id": map, "base": picture}),
    );
    let view = ok(&mut ws, "map.get", json!({"id": map}));
    assert!(view.get("picture").is_none(), "picture gone");
    assert_eq!(view["pins"].as_array().unwrap().len(), 1, "pins stay");
}

#[test]
fn pin_remove_works_on_a_held_pin_and_says_not_found_for_an_unknown_one() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Harbour");
    let pin = save(&mut ws, map, spot, "Boat").unwrap();
    let base = json!({"map": map, "page": spot, "x": 1, "y": 1, "label": "Boat"});
    ok(&mut ws, "pin.remove", json!({"id": pin, "base": base}));
    let gone = ok(&mut ws, "pin.on_page", json!({"page": spot}));
    assert_eq!(gone, json!([]));
    let again = call(&mut ws, "pin.remove", json!({"id": pin, "base": base}));
    assert_eq!(again, Err(ApiError::NotFound));
}

#[test]
fn a_pin_change_with_a_stale_base_is_a_conflict() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Harbour");
    let pin = save(&mut ws, map, spot, "Boat").unwrap();
    let held = draft(map, spot, 1, 1, "Boat");
    let other = draft(map, spot, 1, 1, "Oars");
    let args = |base: &crate::PinDraft| {
        json!({"id": pin, "base": {"map": map, "page": spot, "x": base.x, "y": base.y, "label": base.label},
               "draft": {"map": map, "page": spot, "x": 2, "y": 2, "label": "Boat"}})
    };
    let stale = call(&mut ws, "pin.save", args(&other));
    assert_eq!(stale, Err(ApiError::Conflict));
    let fine = call(&mut ws, "pin.save", args(&held));
    assert!(fine.is_ok(), "{fine:?}");
}

#[test]
fn a_trashed_map_is_hidden_from_the_list_and_from_pin_on_page() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Harbour");
    save(&mut ws, map, spot, "Boat").unwrap();
    ok(&mut ws, "page.trash", json!({"id": map}));
    assert_eq!(ok(&mut ws, "map.list", Value::Null), json!([]));
    assert_eq!(ok(&mut ws, "pin.on_page", json!({"page": spot})), json!([]));
    assert_eq!(
        call(&mut ws, "map.get", json!({"id": map})),
        Err(ApiError::NotFound)
    );
}

#[test]
fn refusals_name_no_title_and_no_label() {
    let mut ws = fresh();
    let (map, spot) = map_and_spot(&mut ws, "Secret Harbour Title");
    let long = "Label Words ".repeat(8);
    let refused = save(&mut ws, map, spot, &long).unwrap_err();
    assert_eq!(refused, ApiError::Pin(PinRefusal::LabelTooLong));
    let text = format!("{refused:?} {refused}");
    assert!(
        !text.contains("Label Words") && !text.contains("Secret"),
        "{text}"
    );
    let unknown = PageId::from_bytes([5; 16]);
    let not_here = save(&mut ws, map, unknown, "x").unwrap_err();
    assert_eq!(
        not_here,
        ApiError::Pin(PinRefusal::PageUnavailable(PageGone::NotHere))
    );
}

#[test]
fn an_unknown_call_name_is_still_unknown() {
    let mut ws = fresh();
    let unknown = call(&mut ws, "map.frobnicate", json!({}));
    assert!(
        matches!(unknown, Err(ApiError::UnknownCall(_))),
        "{unknown:?}"
    );
}

#[test]
fn the_map_kind_has_its_own_wiki_label() {
    let mut ws = fresh();
    let (map, _spot) = map_and_spot(&mut ws, "Harbour");
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    let group = groups
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["kind"] == "map")
        .expect("a group for maps");
    assert_eq!(group["label"], "Maps");
    assert_eq!(group["pages"][0]["id"], json!(map));
}
