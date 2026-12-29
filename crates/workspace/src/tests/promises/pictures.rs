//! Which pictures go with a purge: those of the pages it takes, and no others.

use serde_json::{Value, json};
use wa_domain::{Extra, ImageId, MapSpec, PageId};

use crate::tests::{Ws, create, fresh, ok};

/// A map titled `title` under `parent` that names picture number `n`.
fn map(ws: &mut Ws, title: &str, parent: &Value, n: u8) -> PageId {
    let id = create(ws, "map", title, parent);
    let id: PageId = serde_json::from_value(id).unwrap();
    ws.state.pages.get_mut(&id).unwrap().meta.map = Some(MapSpec {
        image: Some(ImageId::from_bytes([n; 16])),
        extra: Extra::new(),
    });
    id
}

#[test]
fn a_purge_takes_the_pictures_of_the_map_and_of_the_trashed_maps_below_it() {
    let mut ws = fresh();
    let coast = map(&mut ws, "Coast", &Value::Null, 1);
    let harbour = map(&mut ws, "Harbour", &json!(coast), 2);
    let kept = map(&mut ws, "Reed marsh", &Value::Null, 3);
    let picture = |n: u8| ImageId::from_bytes([n; 16]);
    assert_eq!(ws.map_picture(harbour), Some(picture(2)));
    assert_eq!(ws.map_picture(kept), Some(picture(3)));
    ok(&mut ws, "page.trash", json!({"id": coast}));
    let mut taken = ws.pictures_purged_with(coast);
    taken.sort_unstable();
    assert_eq!(taken, [picture(1), picture(2)]);
    assert_eq!(ws.pictures_purged_with(harbour), [picture(2)]);
}
