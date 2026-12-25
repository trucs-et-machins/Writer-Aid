//! The Maps group of `wiki.list` (ADR 0029): always listed, with or without pages.

use serde_json::{Value, json};

use super::{create, fresh, id_of, ok, titles};

/// The group of kind `map` in a `wiki.list` answer.
fn maps_group(groups: &Value) -> &Value {
    groups
        .as_array()
        .and_then(|list| list.iter().find(|group| group["kind"] == "map"))
        .unwrap_or(&Value::Null)
}

#[test]
fn maps_group_is_listed_on_an_empty_vault() {
    let mut ws = fresh();
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    let group = maps_group(&groups);
    assert_eq!(group["label"], "Maps", "built-in label");
    assert_eq!(
        group["icon"], "location_on",
        "icon that exists in the sprite"
    );
    assert_eq!(group["pages"], json!([]), "empty group");
}

#[test]
fn maps_group_lists_map_pages_by_title() {
    let mut ws = fresh();
    create(&mut ws, "map", "Harbour", &Value::Null);
    create(&mut ws, "map", "Coast", &Value::Null);
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    let pages = &maps_group(&groups)["pages"];
    assert_eq!(titles(pages, ""), ["Coast", "Harbour"], "by title");
    assert_eq!(pages[0]["kind"], "map", "kind is map");
    assert_eq!(pages[0]["id"], id_of(&ws, "Coast"), "row is the map page");
}
