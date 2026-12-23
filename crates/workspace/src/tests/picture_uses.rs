//! What counts as a use of a picture (ADR 0029): every page that names it, trashed maps and
//! conflict copies included, so no purge takes a picture one of them still names.

use serde_json::{Value, json};
use wa_api::{PictureState, Request, TrashPage};
use wa_domain::{Id, ImageId, Timestamp};

use super::{Ws, create, fresh, ok, pid};
use crate::PictureFact;

/// The picture every test names.
fn picture() -> ImageId {
    Id::from_bytes([30; 16])
}

/// Tells the workspace that the test picture is here.
fn here(ws: &mut Ws) {
    ws.set_pictures([(
        picture(),
        PictureFact {
            state: PictureState::Here,
            width: 1200,
            height: 800,
        },
    )]);
}

#[test]
fn a_picture_is_used_while_a_map_names_it() {
    let mut ws = fresh();
    create(&mut ws, "map", "Harbour", &Value::Null);
    let map = pid(&ws, "Harbour");
    here(&mut ws);
    ok(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": null, "image": picture()}),
    );
    assert_eq!(ws.picture_uses(picture()), 1);
    ok(
        &mut ws,
        "map.remove_image",
        json!({"id": map, "base": picture()}),
    );
    assert_eq!(ws.picture_uses(picture()), 0);
}

#[test]
fn a_trashed_map_and_a_conflict_copy_still_use_the_picture() {
    let mut ws = fresh();
    create(&mut ws, "map", "Harbour", &Value::Null);
    let map = pid(&ws, "Harbour");
    here(&mut ws);
    ok(
        &mut ws,
        "map.set_image",
        json!({"id": map, "base": null, "image": picture()}),
    );
    let copy = ws.state.pages[&map].clone();
    let copy_id = Id::from_bytes([31; 16]);
    assert!(
        ws.add_conflict_copy(copy_id, copy, Timestamp::from_millis(5))
            .unwrap()
    );
    assert_eq!(ws.picture_uses(picture()), 2, "the map and its copy");
    let trash = Request::new(&TrashPage { id: map }).unwrap();
    ws.handle(&trash, Timestamp::from_millis(6)).unwrap();
    assert_eq!(ws.picture_uses(picture()), 2, "trashed still counts");
}
