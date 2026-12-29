//! `conflict.list`: one item per conflict the writer can settle, and the count agrees with it.

use serde_json::{Value, json};
use wa_api::Conflict;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{
    Extra, MarkId, MarkRecord, PageId, PageRecord, PinRecord, Relation, RelationId, RelationRecord,
};

use super::marks::{mark, queue, scene};
use super::pins::{held, map_page, pin_n, spot_page};
use super::{NOW, Ws, create, fresh, ok, pid};

/// Keeps a copy of the mark `id`, as sync does when another device changed it.
fn mark_copy(ws: &mut Ws, id: MarkId, copy: u8) {
    let MarkRecord::Live(version) = ws.state.marks[&id].clone() else {
        panic!("live");
    };
    assert_eq!(
        ws.marks()
            .add_copy(MarkId::from_bytes([copy; 16]), *version),
        Ok(true)
    );
}

/// A page titled `title` that sync kept as a conflict copy.
fn page_copy(ws: &mut Ws, title: &str) -> PageId {
    create(ws, "note", title, &Value::Null);
    let id = pid(ws, title);
    let mut page = ws.state.pages[&id].clone();
    page.meta.tags.push(CONFLICT_TAG.to_owned());
    ws.apply_page(PageRecord::Live(Box::new(page)));
    id
}

/// A relationship between `from` and `to` that sync kept as a conflict copy.
fn relation_copy(ws: &mut Ws, byte: u8, from: PageId, to: PageId) -> RelationId {
    let relation = Relation {
        id: RelationId::from_bytes([byte; 16]),
        from,
        to,
        label: "mentor of".to_owned(),
        back: "student of".to_owned(),
        note: String::new(),
        start: None,
        end: None,
        conflict: true,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    let id = relation.id;
    ws.relations()
        .apply(RelationRecord::Live(Box::new(relation)));
    id
}

/// The kinds of the items, in the order the panel lists them (the `sort` tag each carries).
fn sorts(ws: &Ws) -> Vec<String> {
    ws.conflicts().iter().map(sort_of).collect()
}

/// The `sort` tag of one item.
fn sort_of(item: &Conflict) -> String {
    let value = serde_json::to_value(item).unwrap();
    value["sort"].as_str().unwrap().to_owned()
}

#[test]
fn a_story_mark_copy_is_counted_and_listed_where_the_count_says() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "rain", "setup");
    mark_copy(&mut ws, id, 9);
    assert_eq!(ws.conflicts().len(), 1, "the count and the list agree");
    assert_eq!(
        queue(&mut ws).len(),
        0,
        "the revision queue never shows setups"
    );
    assert_eq!(sorts(&ws), ["story_mark"]);
    let listed = ws.conflicts();
    let story = serde_json::to_value(&listed[0]).unwrap();
    assert_eq!(story["found"], true, "its passage is there");
    let page = &story["page"];
    let read = ok(&mut ws, "read.pages", json!({ "root": page }));
    let copy = MarkId::from_bytes([9; 16]).to_string();
    assert!(
        read.to_string().contains(&copy),
        "the reading view shows it: {read}"
    );
}

#[test]
fn every_sort_of_conflict_is_listed_once_in_panel_order() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let maren = spot_page(&mut ws, "Maren");
    let scene = scene(&mut ws);
    page_copy(&mut ws, "Draft (conflict copy)");
    relation_copy(&mut ws, 1, spot, maren);
    let reading = mark(&mut ws, &scene, "rain", "fix");
    mark_copy(&mut ws, reading, 2);
    let story = mark(&mut ws, &scene, "harbour", "setup");
    mark_copy(&mut ws, story, 3);
    ws.pins()
        .apply(PinRecord::Live(Box::new(held(pin_n(4), map, spot, true))));
    assert_eq!(
        sorts(&ws),
        ["page", "relation", "mark", "story_mark", "pin"]
    );
    assert_eq!(ws.conflicts().len(), 5, "one item each");
    ok(
        &mut ws,
        "mark.done",
        json!({"id": MarkId::from_bytes([2; 16]), "done": true}),
    );
    assert_eq!(ws.conflicts().len(), 4, "a done mark is settled");
}

#[test]
fn what_no_screen_shows_is_neither_listed_nor_counted() {
    let mut ws = fresh();
    let (map, spot) = (map_page(&mut ws, "Coast"), spot_page(&mut ws, "Iris"));
    let maren = spot_page(&mut ws, "Maren");
    let scene = scene(&mut ws);
    let trashed_copy = page_copy(&mut ws, "Old (conflict copy)");
    ok(&mut ws, "page.trash", json!({"id": trashed_copy}));
    relation_copy(&mut ws, 1, spot, maren);
    ok(&mut ws, "page.trash", json!({"id": maren}));
    relation_copy(
        &mut ws,
        2,
        PageId::from_bytes([7; 16]),
        PageId::from_bytes([8; 16]),
    );
    let story = mark(&mut ws, &scene, "harbour", "setup");
    mark_copy(&mut ws, story, 3);
    ws.pins()
        .apply(PinRecord::Live(Box::new(held(pin_n(4), map, spot, true))));
    ok(&mut ws, "page.trash", json!({"id": scene}));
    ok(&mut ws, "page.trash", json!({"id": map}));
    assert_eq!(ws.conflicts(), Vec::new(), "nothing a screen shows");
    assert_eq!(ws.conflicts().len(), 0, "the count agrees");
}

#[cfg(feature = "demo")]
#[test]
fn the_demo_book_has_one_copy_to_settle() {
    let ws = crate::Workspace::demo(crate::MemoryStore::default(), NOW).unwrap();
    let listed = ws.conflicts();
    assert_eq!(listed.len(), 1, "the copy of Maren's boat: {listed:?}");
    assert_eq!(sort_of(&listed[0]), "pin", "{listed:?}");
}
