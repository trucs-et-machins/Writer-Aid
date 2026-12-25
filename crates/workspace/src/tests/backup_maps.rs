//! Maps in the plain-text backup (F-BK1): what `export.check` counts, the map key, the counts in
//! the manifest, and the format of a backup without maps.

use serde_json::{Value, json};
use wa_api::PictureState;
use wa_domain::{Extra, ImageId, MapSpec, Page, PageId};

use super::pins::map_page;
use super::{Ws, call, fresh, ok, pid};
use crate::PictureFact;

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

/// The content of the file at `path`, if the backup has it.
fn content(reply: &Value, path: &str) -> Option<String> {
    let files = reply["files"].as_array()?;
    let found = files.iter().find(|file| file[0] == path)?;
    Some(found[1].as_str()?.to_owned())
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

/// A vault with two maps, one with a picture.
fn mapped_vault() -> (Ws, PageId) {
    let mut ws = fresh();
    let coast = map_page(&mut ws, "Coast");
    picture(&mut ws, coast);
    map_page(&mut ws, "Hills");
    (ws, coast)
}

#[test]
fn export_check_counts_map_pictures_and_writes_nothing() {
    let (mut ws, _coast) = mapped_vault();
    let pages = ws.state.pages.clone();
    let check = ok(&mut ws, "export.check", json!({}));
    assert_eq!(
        check,
        json!({"mapsWithoutImage": 1, "images": 0, "pins": 0})
    );
    assert_eq!(ws.state.pages, pages, "no page changed");
}

#[test]
fn the_map_key_and_the_picture_count_travel_with_the_backup() {
    let (mut ws, _coast) = mapped_vault();
    let reply = export(&mut ws);
    assert_eq!(reply["maps_without_images"], json!(1));
    let coast_file = file_with(&reply, "title: \"Coast\"");
    assert!(
        coast_file.contains(&format!("\"map\":{{\"image\":\"{PICTURE}\"}}")),
        "the map key is written"
    );
    let manifest: Value =
        serde_json::from_str(&content(&reply, "writer-aid-export.json").unwrap()).unwrap();
    assert_eq!(
        (
            manifest["writer-aid-export"].clone(),
            manifest["maps"].clone(),
            manifest["images_left_out"].clone()
        ),
        (json!(1), json!(2), json!(1)),
        "maps are counted, the picture left out is counted, the format stays 1"
    );
    let before: Vec<PageId> = ws.state.pages.keys().copied().collect();
    let report = call(
        &mut ws,
        "import.files",
        json!({"files": reply["files"], "parent": null}),
    )
    .unwrap();
    assert_eq!(report["maps_without_image"], json!(1));
    let copy = new_page(&ws, &before, "Coast");
    assert_eq!(
        copy.meta.map.as_ref().and_then(|map| map.image),
        ImageId::parse(PICTURE).ok(),
        "the picture id is kept on the imported map"
    );
}

#[test]
fn a_backup_without_maps_is_format_one_with_no_map_keys() {
    let mut ws = fresh();
    let reply = export(&mut ws);
    let manifest: Value =
        serde_json::from_str(&content(&reply, "writer-aid-export.json").unwrap()).unwrap();
    assert_eq!(manifest["writer-aid-export"], json!(1));
    for key in ["maps", "images_left_out", "marks"] {
        assert!(manifest.get(key).is_none(), "{key} is left out at 0");
    }
    assert_eq!(reply["maps_without_images"], json!(0));
    assert!(
        !reply["files"].to_string().contains("\\\"map\\\""),
        "no page carries a map key"
    );
}

/// The `export.check` reply for `scope`.
fn check_of(ws: &mut Ws, scope: &Value) -> Value {
    ok(ws, "export.check", json!({ "scope": scope }))
}

/// Takes the picture off the map `id`, in memory only, as `picture` puts it on.
fn unpicture(ws: &mut Ws, id: PageId) {
    let page = ws.state.pages.get_mut(&id).unwrap();
    page.meta.map = Some(MapSpec {
        image: None,
        extra: Extra::new(),
    });
}

#[test]
fn a_map_in_the_trash_is_not_counted() {
    let (mut ws, coast) = mapped_vault();
    ok(&mut ws, "page.trash", json!({ "id": coast }));
    assert_eq!(
        check_of(&mut ws, &json!({"type": "vault"}))["mapsWithoutImage"],
        json!(0)
    );
}

#[test]
fn a_map_whose_picture_was_removed_is_not_counted() {
    let (mut ws, coast) = mapped_vault();
    unpicture(&mut ws, coast);
    assert_eq!(
        check_of(&mut ws, &json!({"type": "vault"}))["mapsWithoutImage"],
        json!(0)
    );
}

#[test]
fn a_subtree_check_counts_only_its_own_maps() {
    let (mut ws, _coast) = mapped_vault();
    let book = pid(&ws, "My Book");
    assert_eq!(
        check_of(&mut ws, &json!({"type": "vault"}))["mapsWithoutImage"],
        json!(1)
    );
    assert_eq!(
        check_of(&mut ws, &json!({"type": "subtree", "root": book}))["mapsWithoutImage"],
        json!(0),
    );
}

#[test]
fn an_imported_map_lacks_its_picture_only_where_the_picture_is_not() {
    let (mut ws, _coast) = mapped_vault();
    let files = export(&mut ws)["files"].clone();
    let call = json!({"files": files, "parent": null});
    let elsewhere = ok(&mut fresh(), "import.files", call.clone());
    assert_eq!(elsewhere["maps_without_image"], json!(1));
    let fact = PictureFact {
        state: PictureState::Here,
        width: 1,
        height: 1,
    };
    ws.set_picture(ImageId::parse(PICTURE).unwrap(), Some(fact));
    let here = ok(&mut ws, "import.files", call);
    assert_eq!(here["maps_without_image"], json!(0));
}
