//! Built-in kinds without their template page (not synced yet, or purged): characters stay in
//! the wiki, captures in the inbox, templates in their group.

use serde_json::{Value, json};
use wa_domain::builtin;

use crate::tests::{create, fresh, me, ok, titles};
use crate::{MemoryStore, Workspace};

#[test]
fn pages_of_a_built_in_kind_stay_where_they_belong_without_their_template() {
    let mut ws = fresh();
    for kind in ["character", "place", "lore", "note", "scene"] {
        create(&mut ws, kind, &format!("A {kind}"), &Value::Null);
    }
    ok(&mut ws, "inbox.capture", json!({"text": "An idea"}));
    let mut loaded = ws.store().loaded();
    loaded.pages.retain(|page| {
        let template = page.meta.template.as_ref();
        template.is_none_or(|spec| spec.kind.as_str() == builtin::NOTE)
    });
    let store = MemoryStore::default();
    let mut later = Workspace::open(loaded, me(), "Desktop".to_owned(), store);
    let groups = ok(&mut later, "wiki.list", Value::Null);
    let mut shown: Vec<(&str, &str)> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            let text = |key: &str| group[key].as_str().unwrap();
            (text("kind"), text("behavior"))
        })
        .collect();
    shown.sort_unstable();
    let expected = [
        ("character", "bible"),
        ("lore", "bible"),
        ("map", "note"),
        ("note", "note"),
        ("place", "bible"),
        ("template", "template"),
    ];
    assert_eq!(shown, expected, "no capture or scene among them");
    let inbox = ok(&mut later, "inbox.list", Value::Null);
    assert_eq!(titles(&inbox, ""), ["An idea"]);
}

#[test]
fn every_group_of_a_new_vault_has_a_name_and_an_icon() {
    let mut ws = fresh();
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    for group in groups.as_array().unwrap() {
        for key in ["label", "icon"] {
            assert_ne!(group[key], "", "{key} of {}", group["kind"]);
        }
    }
}
