//! Taking a replacement back, page by page, never over anything written since (ADR 0039).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{MarkRecord, Page, PageId, Timestamp};

use super::marks::mark;
use super::replace::{everywhere, page, replace, what};
use super::{Ws, call, create, fresh, id_of, ok, reopened, write};

/// Every page without its time of change, and where each mark is.
pub(super) fn view(ws: &Ws) -> (BTreeMap<PageId, Page>, Vec<Value>) {
    let mut pages = ws.state.pages.clone();
    for page in pages.values_mut() {
        page.meta.updated = Timestamp::from_millis(0);
    }
    let marks = ws.state.marks.values().map(|record| match record {
        MarkRecord::Live(mark) => json!([mark.id, mark.page, mark.anchor]),
        MarkRecord::Gone(gone) => json!(gone.id),
    });
    (pages, marks.collect())
}

pub(super) fn undo(ws: &mut Ws, done: &Value) -> Result<Value, ApiError> {
    call(ws, "replace.undo", json!({"undo": done["undo"]}))
}

/// Three pages naming Iris, one with a mark on the name; answers the scenes.
pub(super) fn world(ws: &mut Ws) -> [Value; 2] {
    let first = id_of(ws, "Scene 1");
    write(ws, &first, "Iris came. [[Iris]] left.");
    let chapter = id_of(ws, "Chapter 1");
    let second = create(ws, "scene", "Iris alone", &chapter);
    write(ws, &second, "Nobody saw Iris’s lamp.");
    let sheet = create(ws, "character", "Iris", &Value::Null);
    write(ws, &sheet, "Iris is tall.");
    mark(ws, &first, "Iris came", "fix");
    mark(ws, &second, "Iris’s lamp", "good");
    [first, second]
}

#[test]
fn it_is_taken_back_whole_once() {
    let mut ws = fresh();
    world(&mut ws);
    let before = view(&ws);
    let done = replace(&mut ws, &everywhere("Iris", "Maeve"));
    assert_eq!(done["pages"], 3);
    assert_ne!(view(&ws), before);
    let undone = undo(&mut ws, &done).unwrap();
    assert_eq!(
        undone,
        json!({"pages": 3, "left": [], "marks_behind": false, "again": false})
    );
    assert_eq!(view(&ws), before, "text, titles, marks");
    assert_eq!(view(&reopened(&ws)), before, "on disk too");
    assert_eq!(undo(&mut ws, &done), Err(ApiError::NotFound), "once");
}

#[test]
fn a_page_written_since_keeps_it_and_the_others_go_back() {
    let mut ws = fresh();
    let [first, second] = world(&mut ws);
    let old = page(&ws, &second);
    let done = replace(&mut ws, &what("Iris", "Maeve"));
    write(&mut ws, &first, "Maeve came. Typed since.");
    ok(
        &mut ws,
        "page.move",
        json!({"id": second, "parent": null, "before": null}),
    );
    let marks = view(&ws).1;
    let undone = undo(&mut ws, &done).unwrap();
    assert_eq!(undone["pages"], 1);
    assert_eq!(
        undone["left"],
        json!([{"id": first, "title": "Scene 1", "why": "changed"}])
    );
    assert_eq!(page(&ws, &first).body, "Maeve came. Typed since.");
    let back = page(&ws, &second);
    assert_eq!((&back.body, &back.meta.title), (&old.body, &old.meta.title));
    assert_eq!(back.meta.parent, None, "it stays where it was moved");
    let moved = view(&ws)
        .1
        .iter()
        .zip(&marks)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(moved, 1, "only the marks of the page that went back");
}

#[test]
fn trashed_and_purged_pages_are_left_and_named() {
    let mut ws = fresh();
    let [first, second] = world(&mut ws);
    let done = replace(&mut ws, &what("Iris", "Maeve"));
    ok(&mut ws, "page.trash", json!({"id": first}));
    ok(&mut ws, "page.trash", json!({"id": second}));
    ok(&mut ws, "page.purge", json!({"id": second}));
    let undone = undo(&mut ws, &done).unwrap();
    let why: Vec<&Value> = undone["left"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["why"])
        .collect();
    assert_eq!(why, ["gone", "gone"]);
    assert_eq!(undone["left"][1]["title"], "Maeve alone");
    assert!(page(&ws, &first).body.starts_with("Maeve"), "not touched");
}

#[test]
fn a_newer_replacement_or_a_lock_ends_it() {
    let mut ws = fresh();
    let [first, _] = world(&mut ws);
    let old = replace(&mut ws, &what("came", "ran"));
    let new = replace(&mut ws, &what("Iris", "Maeve"));
    assert_eq!(undo(&mut ws, &old), Err(ApiError::NotFound));
    let mut later = reopened(&ws);
    assert_eq!(undo(&mut later, &new), Err(ApiError::NotFound), "locked");
    assert_eq!(later.state.snapshots.len(), 3, "the snapshots are there");
    undo(&mut ws, &new).unwrap();
    assert_eq!(page(&ws, &first).body, "Iris ran. [[Iris]] left.");
}

#[test]
fn a_mark_made_since_follows_its_passage_back() {
    let mut ws = fresh();
    let [first, _] = world(&mut ws);
    let done = replace(&mut ws, &what("Iris", "Maeve"));
    let new = mark(&mut ws, &first, "Maeve came", "good");
    let undone = undo(&mut ws, &done).unwrap();
    assert_eq!(undone["marks_behind"], false);
    let spans = ok(&mut ws, "mark.page", json!({"id": first}));
    let span = spans
        .as_array()
        .unwrap()
        .iter()
        .find(|it| it["id"] == json!(new));
    assert_eq!(span.unwrap()["to"], 9, "on Iris came");
}
