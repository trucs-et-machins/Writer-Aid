//! Which pins the map calls show, what they say of each, and the removal of one (ADR 0029).

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{PageId, PinRecord};

use super::pins::{held, map_page, page_call, pin_n, save, spot_page};
use super::{Ws, at, call, fresh, ok};

/// Applies a conflict copy numbered `n`, as sync would hold it.
fn copy(ws: &mut Ws, n: u16, map: PageId, page: PageId) {
    let mut pin = held(pin_n(n), map, page, true);
    pin.of = Some(pin_n(n + 100));
    ws.pins().apply(PinRecord::Live(Box::new(pin)));
}

/// The `gone` of each pin `map.get` shows.
fn gone(ws: &mut Ws, map: PageId) -> Vec<Value> {
    let view = ok(ws, "map.get", json!({"id": map}));
    let pins = view["pins"].as_array().unwrap();
    pins.iter().map(|pin| pin["gone"].clone()).collect()
}

#[test]
fn a_pin_of_a_trashed_page_is_left_out_until_the_restore() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    save(&mut ws, map, spot, "").unwrap();
    copy(&mut ws, 1, map, spot);
    page_call(&mut ws, "page.trash", spot);
    let listed = ok(&mut ws, "map.list", Value::Null);
    assert_eq!(
        (&listed[0]["pins"], &listed[0]["conflicts"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(gone(&mut ws, map), Vec::<Value>::new());
    assert_eq!(ok(&mut ws, "pin.on_page", json!({"page": spot})), json!([]));
    assert_eq!(ws.pins().open_conflicts(), 0, "nothing to settle");
    page_call(&mut ws, "page.restore", spot);
    let restored = ok(&mut ws, "map.list", Value::Null);
    assert_eq!(
        (&restored[0]["pins"], &restored[0]["conflicts"]),
        (&json!(2), &json!(1))
    );
    assert_eq!(ws.pins().open_conflicts(), 1);
}

#[test]
fn a_pin_says_whether_its_page_is_not_here_or_purged_and_whose_copy_it_is() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    copy(&mut ws, 1, map, PageId::from_bytes([7; 16]));
    assert_eq!(gone(&mut ws, map), vec![json!("notHere")]);
    copy(&mut ws, 1, map, spot);
    page_call(&mut ws, "page.trash", spot);
    page_call(&mut ws, "page.purge", spot);
    assert_eq!(gone(&mut ws, map), vec![json!("purged")]);
    let view = ok(&mut ws, "map.get", json!({"id": map}));
    assert_eq!(view["pins"][0]["of"], json!(pin_n(101)));
}

#[test]
fn a_purged_map_takes_its_conflict_copies() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    copy(&mut ws, 1, map, spot);
    page_call(&mut ws, "page.trash", map);
    assert_eq!(
        ws.pins().open_conflicts(),
        0,
        "a trashed map counts nothing"
    );
    page_call(&mut ws, "page.purge", map);
    assert!(ws.pins().get(pin_n(1)).is_none(), "marked with the map");
    copy(&mut ws, 2, map, spot);
    assert_eq!(ws.pins().sweep(at(1)).unwrap(), 1, "a late one too");
}

#[test]
fn a_removal_of_a_pin_that_changed_since_it_was_seen_is_a_conflict() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let pin = save(&mut ws, map, spot, "Boat").unwrap();
    let seen = |x: u32| json!({"map": map, "page": spot, "x": x, "y": 1, "label": "Boat"});
    let stale = call(&mut ws, "pin.remove", json!({"id": pin, "base": seen(9)}));
    assert_eq!(stale, Err(ApiError::Conflict));
    assert!(ws.pins().get(pin).is_some(), "the pin stays");
    ok(&mut ws, "pin.remove", json!({"id": pin, "base": seen(1)}));
}

#[test]
fn maps_are_listed_in_title_order_whatever_the_case() {
    let mut ws = fresh();
    let spot = spot_page(&mut ws, "Iris");
    for title in ["Zoo", "alps", "Bay"] {
        let map = map_page(&mut ws, title);
        save(&mut ws, map, spot, "").unwrap();
    }
    let titles = |value: &Value, key: &str| -> Vec<String> {
        let rows = value.as_array().unwrap().iter();
        rows.map(|row| row[key].as_str().unwrap().to_owned())
            .collect()
    };
    let listed = ok(&mut ws, "map.list", Value::Null);
    assert_eq!(titles(&listed, "title"), ["alps", "Bay", "Zoo"]);
    let on_page = ok(&mut ws, "pin.on_page", json!({"page": spot}));
    assert_eq!(titles(&on_page, "mapTitle"), ["alps", "Bay", "Zoo"]);
}

#[test]
fn a_save_of_a_copy_as_it_is_clears_the_flag_and_its_source() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    copy(&mut ws, 1, map, spot);
    let seen = json!({"map": map, "page": spot, "x": 1, "y": 1, "label": ""});
    let args = json!({"id": pin_n(1), "base": seen, "draft": seen});
    ok(&mut ws, "pin.save", args);
    let pins = ws.pins();
    let held = pins.get(pin_n(1)).unwrap();
    assert!(!held.conflict && held.of.is_none());
}
