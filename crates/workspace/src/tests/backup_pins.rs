//! Pins in the plain-text backup (F-BK2): rebinding on import, pins left out, damaged and
//! hostile pins files, and the switch that keeps pins out of a real session.

use serde_json::{Value, json};
use wa_domain::{Extra, ImageId, MapSpec, Page, PageId, PinId};

use super::pins::{map_page, save, spot_page};
use super::{Ws, call, fresh, ok};

/// A picture id in the form ids take.
const PICTURE: &str = "1pj6se48sc43j6kvzvt5g08jrt";

/// Gives the map `id` a picture, in memory only.
fn picture(ws: &mut Ws, id: PageId) {
    let image = ImageId::parse(PICTURE).unwrap();
    let page = ws.state.pages.get_mut(&id).unwrap();
    page.meta.map = Some(MapSpec {
        image: Some(image),
        extra: Extra::new(),
    });
}

/// The whole vault's backup reply.
pub(super) fn export(ws: &mut Ws) -> Value {
    ok(ws, "export.backup", json!({"scope": {"type": "vault"}}))
}

/// Imports `files` as new pages, with pins switched on.
pub(super) fn import_with_pins(ws: &mut Ws, files: &Value) -> Value {
    call(
        ws,
        "import.files",
        json!({"files": files, "parent": null, "with_pins": true}),
    )
    .unwrap()
}

/// The page titled `title` that is not in `before`.
fn new_page(ws: &Ws, before: &[PageId], title: &str) -> Page {
    let found: Vec<&Page> = ws
        .state
        .pages
        .values()
        .filter(|page| page.meta.title == title && !before.contains(&page.id))
        .collect();
    assert_eq!(found.len(), 1, "one new {title}");
    found[0].clone()
}

/// A pin id from a number up to 2^32.
pub(super) fn pin_id(n: u32) -> PinId {
    let mut bytes = [0; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 2;
    PinId::from_bytes(bytes)
}

/// A vault with a map (with a picture), a page, and one pin between them.
pub(super) fn pinned_vault() -> (Ws, PageId, PageId) {
    let mut ws = fresh();
    let coast = map_page(&mut ws, "Coast");
    picture(&mut ws, coast);
    let mira = spot_page(&mut ws, "Mira");
    save(&mut ws, coast, mira, "well").unwrap();
    (ws, coast, mira)
}

#[test]
fn pins_come_back_on_the_new_pages_and_map() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let old_pin = ws.state.pins.all().next().unwrap().id;
    let reply = export(&mut ws);
    let before: Vec<PageId> = ws.state.pages.keys().copied().collect();
    let report = import_with_pins(&mut ws, &reply["files"]);
    assert_eq!(
        (report["pins"].clone(), report["pins_left_out"].clone()),
        (json!(1), json!(0)),
        "one pin imported, none left out"
    );
    let (new_coast, new_mira) = (
        new_page(&ws, &before, "Coast"),
        new_page(&ws, &before, "Mira"),
    );
    let pin = ws
        .state
        .pins
        .all()
        .find(|pin| pin.map == new_coast.id)
        .expect("the pin came back on the new map");
    assert_eq!(pin.page, new_mira.id, "points at the new page");
    assert_eq!((pin.x, pin.y, pin.label.as_str()), (1, 1, "well"));
    assert_ne!(pin.id, old_pin, "a new id");
    assert!(ws.state.pins.get(old_pin).is_some(), "the old pin stays");
}

#[test]
fn a_pin_whose_page_is_not_in_the_backup_is_counted_not_lost() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    let mut files = reply["files"].clone();
    files
        .as_array_mut()
        .unwrap()
        .retain(|file| !file[0].as_str().unwrap().ends_with("Mira.md"));
    let before: Vec<PageId> = ws.state.pages.keys().copied().collect();
    let report = import_with_pins(&mut ws, &files);
    let mira_back = ws
        .state
        .pages
        .values()
        .filter(|page| page.meta.title == "Mira" && !before.contains(&page.id))
        .count();
    assert_eq!(mira_back, 0, "the page was not in the backup");
    assert_eq!(
        (report["pins"].clone(), report["pins_left_out"].clone()),
        (json!(0), json!(1)),
        "the pin is counted as left out"
    );
    assert_eq!(new_page(&ws, &before, "Coast").meta.title, "Coast");
}

#[test]
fn a_damaged_pins_file_is_named_and_the_pages_still_import() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let mut reply = export(&mut ws);
    for file in reply["files"].as_array_mut().unwrap() {
        if file[0] == "writer-aid-pins.json" {
            file[1] = json!("{not json");
        }
    }
    let before: Vec<PageId> = ws.state.pages.keys().copied().collect();
    let report = import_with_pins(&mut ws, &reply["files"]);
    new_page(&ws, &before, "Coast");
    new_page(&ws, &before, "Mira");
    assert_eq!(report["pins"], json!(0));
    assert_eq!(report["skipped"][0]["file"], json!("writer-aid-pins.json"));
}

#[test]
fn one_bad_pin_is_named_and_the_others_import() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let mut reply = export(&mut ws);
    for file in reply["files"].as_array_mut().unwrap() {
        if file[0] == "writer-aid-pins.json" {
            let mut text: Value = serde_json::from_str(file[1].as_str().unwrap()).unwrap();
            let mut bad = text["pins"][0].clone();
            bad["id"] = json!(pin_id(7));
            bad["x"] = json!(10_001);
            text["pins"].as_array_mut().unwrap().push(bad);
            file[1] = json!(serde_json::to_string(&text).unwrap());
        }
    }
    let report = import_with_pins(&mut ws, &reply["files"]);
    assert_eq!(report["pins"], json!(1), "the good pin is imported");
    assert_eq!(
        report["skipped"][0]["reason"],
        json!("some pins could not be read")
    );
}

#[test]
fn a_hostile_pins_file_stays_within_the_limits() {
    let (mut ws, coast, mira) = pinned_vault();
    let mut reply = export(&mut ws);
    let pins: Vec<Value> = (0..100_000_u32)
        .map(|n| {
            let id = if n == 1 { pin_id(0) } else { pin_id(n) };
            let x = if n % 1000 == 999 { 70_000 } else { 1 };
            json!({"id": id, "map": coast, "page": mira, "x": x, "y": 1,
                "created": "2026-12-01T10:00:00.000Z", "updated": "2026-12-01T10:00:00.000Z"})
        })
        .collect();
    for file in reply["files"].as_array_mut().unwrap() {
        if file[0] == "writer-aid-pins.json" {
            file[1] = json!(serde_json::to_string(&json!({"pins": pins})).unwrap());
        }
    }
    let report = import_with_pins(&mut ws, &reply["files"]);
    assert_eq!(report["pins"], json!(1_000), "at most 1 000 pins on a map");
    let duplicates = 1;
    let bad = 100;
    assert_eq!(
        report["pins_left_out"],
        json!(100_000 - bad - duplicates - 1_000),
        "the rest are counted"
    );
    assert_eq!(
        report["skipped"][0]["reason"],
        json!("some pins could not be read")
    );
}

#[test]
fn importing_the_same_backup_twice_doubles_the_pages_and_the_pins() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    import_with_pins(&mut ws, &reply["files"]);
    import_with_pins(&mut ws, &reply["files"]);
    let titled = |world: &Ws, title: &str| {
        world
            .state
            .pages
            .values()
            .filter(|page| page.meta.title == title)
            .count()
    };
    assert_eq!(
        (titled(&ws, "Coast"), titled(&ws, "Mira")),
        (3, 3),
        "as pages do: each import adds its own copy"
    );
    let ids: std::collections::BTreeSet<PinId> = ws.state.pins.all().map(|pin| pin.id).collect();
    assert_eq!(
        (ws.state.pins.all().count(), ids.len()),
        (3, 3),
        "one original and two copies, each with its own id"
    );
}
