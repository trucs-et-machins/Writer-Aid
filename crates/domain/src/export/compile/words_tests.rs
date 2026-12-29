//! What leaves with the writer's words: removed comments glue nothing, sheets keep their order.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::export::{compile_manuscript, export_markdown};
use crate::ids::PageId;
use crate::kind::template_for;
use crate::page::Page;

const fn id(number: u8) -> PageId {
    PageId::from_bytes([number; 16])
}

fn page(number: u8, kind: &str, body: &str, more: &Value) -> (PageId, Page) {
    let mut json = json!({"id": id(number), "body": body, "meta": {"kind": kind,
        "title": format!("Page {number}"), "parent": null, "rank": "a1", "created": 0,
        "updated": 0}});
    let meta = json["meta"].as_object_mut().unwrap();
    meta.extend(more.as_object().unwrap().clone());
    (id(number), serde_json::from_value(json).unwrap())
}

#[test]
fn a_removed_comment_never_joins_two_words() {
    for (typed, compiled) in [
        ("The gate%%which?%% opened.", "The gate opened."),
        ("The gate %%which?%%opened.", "The gate opened."),
        ("The gate %%which?%% opened.", "The gate opened."),
        (
            "The %%a%% %%b%% gate%%c%% %%d%% opened.",
            "The gate opened.",
        ),
        ("One.\n%%a%% Two.", "One.\n Two."),
    ] {
        let pages = BTreeMap::from([page(1, "scene", typed, &json!({}))]);
        let text = compile_manuscript(id(1), &pages);
        assert_eq!(text, format!("{compiled}\n"), "{typed}");
    }
}

/// A template page for characters whose sheet asks for `fields`, in that order.
fn template(number: u8, fields: [&str; 2], trashed: bool) -> (PageId, Page) {
    let fields = fields.map(|key| json!({"key": key, "label": key, "ty": {"type": "text"}}));
    let spec = json!({"kind": "character", "behavior": "bible", "icon": "person",
        "fields": fields});
    let trashed = trashed.then_some(1);
    page(
        number,
        "template",
        "",
        &json!({"template": spec, "trashed": trashed}),
    )
}

#[test]
fn a_sheet_is_exported_in_the_order_the_app_shows_it() {
    let sheet = json!({"fields": {"age": {"type": "text", "value": "52"}, "role": {"type": "text", "value": "captain"}}});
    let bram = page(9, "character", "", &sheet);
    let (ages, roles) = (["age", "role"], ["role", "age"]);
    for templates in [
        [template(1, roles, false), template(2, ages, false)],
        [template(1, ages, false), template(2, roles, false)],
        [template(1, ages, true), template(2, roles, false)],
        [template(1, roles, false), template(2, ages, true)],
        [template(1, roles, true), template(2, ages, true)],
    ] {
        let pages: BTreeMap<_, _> = templates.into_iter().chain([bram.clone()]).collect();
        let shown = template_for(pages.values(), &bram.1.meta.kind).unwrap();
        let shown = shown.meta.template.as_ref().unwrap();
        let files = export_markdown(&pages);
        let file = files.iter().find(|file| file.content.contains("captain"));
        let text = &file.unwrap().content;
        let places: Vec<Option<usize>> = shown
            .fields
            .iter()
            .map(|field| text.find(&format!("\n{}: ", field.key)))
            .collect();
        assert!(
            places.iter().all(Option::is_some),
            "both are written: {text}"
        );
        assert!(places.is_sorted(), "in the order shown: {text}");
    }
}
