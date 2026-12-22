//! Maps and pins in the plain-text backup (F-BK1, F-BK2): what `export.check` counts, the map
//! key, pins rebound on import, pins left out, damaged and hostile pins files, and the format.

use serde_json::{Value, json};
use wa_domain::{Extra, ImageId, MapSpec, Page, PageId};

use super::pins::{map_page, save, spot_page};
use super::{Ws, call, fresh, ok};

/// A picture id in the form ids take.
const PICTURE: &str = "1pj6se48sc43j6kvzvt5g08jrt";

/// Gives the map `id` a picture, in memory only: these tests store no picture bytes.
fn picture(ws: &mut Ws, id: PageId) {
    let image = ImageId::parse(PICTURE).unwrap();
    let page = ws.state.pages.get_mut(&id).unwrap();
    page.meta.map = Some(MapSpec {
        image: Some(image),
        extra: Extra::new(),
    });
}

/// The whole vault's backup reply.
fn export(ws: &mut Ws) -> Value {
    ok(ws, "export.backup", json!({"scope": {"type": "vault"}}))
}

/// The content of the first file whose text holds `needle`.
fn file_with(reply: &Value, needle: &str) -> String {
    let files = reply["files"].as_array().unwrap();
    let found = files
        .iter()
        .find(|file| file[1].as_str().unwrap().contains(needle));
    found.unwrap()[1].as_str().unwrap().to_owned()
}

/// The content of the file at `path`.
fn content(reply: &Value, path: &str) -> Option<String> {
    let files = reply["files"].as_array()?;
    let found = files.iter().find(|file| file[0] == path)?;
    Some(found[1].as_str()?.to_owned())
}

/// Imports `files` as new pages, with pins switched on.
fn import_with_pins(ws: &mut Ws, files: &Value) -> Value {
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

/// A vault with a map (with a picture), a page, and one pin between them.
fn pinned_vault() -> (Ws, PageId, PageId) {
    let mut ws = fresh();
    let coast = map_page(&mut ws, "Coast");
    picture(&mut ws, coast);
    let mira = spot_page(&mut ws, "Mira");
    save(&mut ws, coast, mira, "well").unwrap();
    (ws, coast, mira)
}

#[test]
fn export_check_counts_what_a_backup_leaves_out_and_writes_nothing() {
    let (mut ws, coast, _mira) = pinned_vault();
    map_page(&mut ws, "Hills");
    let pages = ws.state.pages.clone();
    let pins = ws.state.pins.len();
    let check = ok(&mut ws, "export.check", json!({}));
    assert_eq!(
        check,
        json!({"mapsWithoutImage": 1, "pins": 1, "images": 0})
    );
    assert_eq!(ws.state.pages, pages, "no page changed");
    assert_eq!(ws.state.pins.len(), pins, "no pin changed");
    assert!(ws.state.pages.contains_key(&coast));
}

#[test]
fn the_map_key_and_the_picture_count_travel_with_the_backup() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    assert_eq!(reply["maps_without_images"], json!(1));
    let coast_file = file_with(&reply, "title: \"Coast\"");
    assert!(
        coast_file.contains(&format!("\"map\":{{\"image\":\"{PICTURE}\"}}")),
        "the map key is written"
    );
    let before: Vec<PageId> = ws.state.pages.keys().copied().collect();
    let report = import_with_pins(&mut ws, &reply["files"]);
    assert_eq!(report["maps_without_image"], json!(1));
    let copy = new_page(&ws, &before, "Coast");
    assert_eq!(
        copy.meta.map.as_ref().and_then(|map| map.image),
        ImageId::parse(PICTURE).ok(),
        "the picture id is kept on the imported map"
    );
}

#[test]
fn without_the_switch_pins_are_counted_and_none_is_written() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    let pins = ws.state.pins.len();
    let report = call(
        &mut ws,
        "import.files",
        json!({"files": reply["files"], "parent": null}),
    )
    .unwrap();
    assert_eq!(
        (report["pins"].clone(), report["pins_left_out"].clone()),
        (json!(0), json!(1))
    );
    assert_eq!(ws.state.pins.len(), pins, "no pin was created");
}

#[test]
fn pins_make_a_format_two_backup_and_none_keeps_format_one() {
    let mut empty = fresh();
    let plain = export(&mut empty);
    let plain_manifest: Value =
        serde_json::from_str(&content(&plain, "writer-aid-export.json").unwrap()).unwrap();
    assert_eq!(plain_manifest["writer-aid-export"], json!(1));
    for key in ["maps", "images_left_out", "pins", "marks"] {
        assert!(plain_manifest.get(key).is_none(), "{key} is left out at 0");
    }
    assert!(
        content(&plain, "writer-aid-pins.json").is_none(),
        "no pins file"
    );
    assert_eq!(plain["maps_without_images"], json!(0));

    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    let manifest: Value =
        serde_json::from_str(&content(&reply, "writer-aid-export.json").unwrap()).unwrap();
    assert_eq!(
        (
            manifest["writer-aid-export"].clone(),
            manifest["pins"].clone()
        ),
        (json!(2), json!(1))
    );
    assert_eq!(manifest["maps"], json!(1));
    assert_eq!(manifest["images_left_out"], json!(1));
}
