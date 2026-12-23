//! The pins of format-2-i (ADR 0029), synthetic: a map page with a live pin that holds a key
//! this build does not know, a removed pin as its marker, and a conflict copy of the live pin
//! at another place.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};
use wa_domain::{Id, PageRecord, Pin, PinTombstone};
use wa_vault::Vault;
use wa_workspace::Store as _;

use super::cases::id;
use crate::store::VaultStore;

/// The live pin, with the key this build does not know (`hue`).
const LIVE: [u8; 16] = [0x61; 16];
/// The removed pin: its marker.
const GONE: [u8; 16] = [0x62; 16];
/// The conflict copy of the live pin.
const COPY: [u8; 16] = [0x63; 16];
/// The map page the pins sit on.
const MAP: u8 = 40;
/// The scene page the pins point at.
const SPOT: u8 = 1;

/// Writes the map page and the pins of format-2-i into `vault`, each through the store so it
/// is stamped with its lineage as the app stamps it.
pub(super) fn fill(vault: &Arc<Vault>) {
    let mut store = VaultStore::new(Arc::clone(vault), 0);
    let PageRecord::Live(map) = serde_json::from_value::<PageRecord>(map_page()).unwrap() else {
        panic!("the map page is live");
    };
    store.put_page(&map).unwrap();
    let live = pin(
        LIVE,
        &json!({"hue": "blue", "x": 1200, "y": 3400, "label": "Harbour gate",
        "created": 3, "updated": 4}),
    );
    let copy = pin(
        COPY,
        &json!({"conflict": true, "x": 7000, "y": 500, "label": "Harbour gate",
        "created": 5, "updated": 6}),
    );
    store.put_pin(&live).unwrap();
    store.put_pin(&copy).unwrap();
    let gone: PinTombstone =
        serde_json::from_value(json!({"id": id_of(GONE), "deleted": 9})).unwrap();
    store.put_pin_tombstone(&gone).unwrap();
}

/// The id of the pin with bytes `bytes`, as its file name is written.
fn id_of(bytes: [u8; 16]) -> String {
    Id::<()>::from_bytes(bytes).to_string()
}

/// A live pin with id `bytes` on the map of format-2-i, its other fields from `extra`.
fn pin(bytes: [u8; 16], extra: &Value) -> Pin {
    let mut value = json!({"id": id_of(bytes), "map": id(MAP), "page": id(SPOT)});
    value
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(value).unwrap()
}

/// The map page of format-2-i: a page of kind `map`, with no picture.
fn map_page() -> Value {
    json!({"state": "live", "id": id(MAP),
        "meta": {"kind": "map", "title": "A synthetic map", "parent": null, "rank": "V",
            "status": null, "synopsis": "Made up.", "tags": ["test"], "aliases": [],
            "fields": {}, "template": null, "created": 1, "updated": 2, "trashed": null,
            "later": {"deep": [3]}},
        "body": "A synthetic map.", "later": {"deep": [4]}})
}

/// The pin records of format-2-i as the fixture holds them: the live pin with the key this
/// build does not know, the removed pin as its marker, and the conflict copy at its own place.
#[test]
fn format_2_i_pins_say_what_they_were_written_to_say() {
    let text = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/golden/format-2-i/expected.json"),
    )
    .unwrap();
    let records: Value = serde_json::from_slice(&text).unwrap();
    let pin = |bytes: [u8; 16]| records["records"][format!("pins/{}.wa", id_of(bytes))].clone();
    assert_eq!(pin(LIVE)["state"], "live");
    assert_eq!(pin(LIVE)["x"], 1200);
    assert_eq!(pin(LIVE)["y"], 3400);
    assert_eq!(pin(LIVE)["label"], "Harbour gate");
    assert_eq!(
        pin(LIVE)["hue"],
        "blue",
        "the key this build does not know is kept"
    );
    assert_eq!(pin(GONE)["state"], "gone");
    assert_eq!(pin(GONE)["deleted"], 9);
    assert_eq!(pin(COPY)["state"], "live");
    assert_eq!(pin(COPY)["conflict"], true);
    assert_eq!(
        (pin(COPY)["x"].clone(), pin(COPY)["y"].clone()),
        (json!(7000), json!(500))
    );
}
