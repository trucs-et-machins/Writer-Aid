//! What an import promises: whole branches even when it stops half way, each page where it
//! belongs, and an honest report.

use serde_json::{Value, json};
use wa_domain::{MANIFEST_FILE, PageId};

use crate::tests::{Ws, call, create, fresh, id_of, ok, pid};

/// A backup whose files name a scene before its chapter, and the chapter before its book.
fn children_first() -> Value {
    let id = |n: u8| PageId::from_bytes([n; 16]);
    let file = |title: &str, kind: &str, n: u8, parent: &str| {
        format!(
            "---\ntitle: \"{title}\"\nkind: \"{kind}\"\nid: \"{}\"\n{parent}rank: \"V\"\n---\n",
            id(n)
        )
    };
    let under = |n: u8| format!("parent: \"{}\"\n", id(n));
    json!([
        [MANIFEST_FILE, r#"{"writer-aid-export": 1}"#],
        ["A.md", file("New scene", "scene", 1, &under(2))],
        ["B.md", file("New chapter", "chapter", 2, &under(3))],
        ["C.md", file("New book", "book", 3, "")],
    ])
}

#[test]
fn an_import_that_stops_half_way_never_leaves_a_page_without_its_parent() {
    let files = children_first();
    for (accepted, expected) in [
        (1, vec!["New book"]),
        (2, vec!["New book", "New chapter"]),
        (3, vec!["New book", "New chapter", "New scene"]),
    ] {
        let mut ws = fresh();
        ws.store_mut().accept_only = Some(accepted);
        let args = json!({"files": files, "parent": null});
        let imported = call(&mut ws, "import.files", args);
        assert_eq!(imported.is_ok(), accepted == 3, "{imported:?}");
        let pages = ws.store().pages.values();
        let mut stored: Vec<&str> = pages
            .map(|page| page.meta.title.as_str())
            .filter(|title| title.starts_with("New "))
            .collect();
        stored.sort_unstable();
        assert_eq!(stored, expected, "after {accepted} writes");
    }
}

/// The backup of the whole vault.
fn backup(ws: &mut Ws) -> Value {
    let args = json!({"scope": {"type": "vault"}});
    ok(ws, "export.backup", args)["files"].clone()
}

#[test]
fn only_manuscript_pages_go_under_the_chosen_page() {
    let mut old = fresh();
    create(&mut old, "scene", "Loose scene", &Value::Null);
    create(&mut old, "character", "Mira", &Value::Null);
    create(&mut old, "note", "Ideas", &Value::Null);
    let files = backup(&mut old);
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    ok(
        &mut ws,
        "import.files",
        json!({"files": files, "parent": book}),
    );
    let parent = |title: &str| ws.state.pages[&pid(&ws, title)].meta.parent;
    assert_eq!(json!(parent("Loose scene")), book, "in the manuscript");
    assert_eq!(parent("Mira"), None, "characters stay at the top level");
    assert_eq!(parent("Ideas"), None, "notes too");
}

#[test]
fn an_imported_calendar_is_tagged_as_another_version_once() {
    for (tags, expected) in [
        (vec![], json!(["conflict"])),
        (vec!["sea"], json!(["sea", "conflict"])),
        (vec!["conflict"], json!(["conflict"])),
    ] {
        let mut old = fresh();
        let calendar = json!({"months": [{"name": "Thaw", "days": 30}]});
        ok(&mut old, "calendar.set", json!({"calendar": calendar}));
        let mut pages = old.state.pages.values_mut();
        let page = pages.find(|page| page.meta.calendar.is_some()).unwrap();
        page.meta.tags = tags.into_iter().map(str::to_owned).collect();
        let files = backup(&mut old);
        let mut ws = fresh();
        ok(
            &mut ws,
            "import.files",
            json!({"files": files, "parent": null}),
        );
        let mut stored = ws.store().pages.values();
        let imported = stored.find(|it| it.meta.calendar.is_some()).unwrap();
        assert_eq!(json!(imported.meta.tags), expected);
    }
}

#[test]
fn a_backup_without_pins_never_says_the_switch_left_some_out() {
    let files = backup(&mut fresh());
    let args = json!({"files": files, "parent": null, "with_pins": false});
    let report = ok(&mut fresh(), "import.files", args);
    assert_eq!(report["pins_left_out"], json!(0));
    assert_eq!(report["pins_off"], json!(false));
}

#[test]
fn a_snapshot_without_its_page_is_left_out_by_name_not_dropped_in_silence() {
    let mut old = fresh();
    let scene = id_of(&old, "Scene 1");
    let args = json!({"id": scene, "label": "Draft 1"});
    ok(&mut old, "snapshot.take", args);
    let files: Vec<(String, String)> = serde_json::from_value(backup(&mut old)).unwrap();
    let whole = files.len();
    let left: Vec<(String, String)> = files
        .into_iter()
        .filter(|(path, _)| path.contains("Snapshots") || !path.ends_with("Scene 1.md"))
        .collect();
    assert_eq!(left.len(), whole - 1, "only the page's file is missing");
    let mut ws = fresh();
    let report = ok(
        &mut ws,
        "import.files",
        json!({"files": left, "parent": null}),
    );
    assert_eq!(report["snapshots"], json!(0));
    assert!(ws.store().snapshots.is_empty(), "no snapshot of nothing");
    let skipped = report["skipped"].as_array().unwrap().iter();
    let named = skipped.filter(|it| it["reason"] == "its page is not imported");
    assert_eq!(named.count(), 1, "{report}");
}
