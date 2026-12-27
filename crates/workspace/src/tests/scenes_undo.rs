//! Taking back a split or a merge, and leaving alone what changed since (ADR 0033).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wa_api::{ApiError, SceneRefusal};
use wa_domain::{MarkRecord, Page, PageId, Timestamp};

use super::marks::mark;
use super::scenes_merge::{merge, two};
use super::scenes_split::{TAIL, chapter, page, split_at, whole};
use super::{Ws, call, create, fresh, id_of, ok, reopened, write};

/// Pages outside the trash without their time of change, and where each mark is.
fn view(ws: &Ws) -> (BTreeMap<PageId, Page>, Vec<Value>) {
    let mut pages = ws.state.pages.clone();
    pages.retain(|_, page| page.meta.trashed.is_none());
    for page in pages.values_mut() {
        page.meta.updated = Timestamp::from_millis(0);
    }
    let marks = ws.state.marks.values().map(|record| match record {
        MarkRecord::Live(mark) => json!([mark.id, mark.page, mark.anchor]),
        MarkRecord::Gone(gone) => json!(gone.id),
    });
    (pages, marks.collect())
}

fn undo(ws: &mut Ws, made: &Value) -> Result<Value, ApiError> {
    call(ws, "scene.undo", json!({"undo": made["undo"]}))
}

const CHANGED: ApiError = ApiError::Scene(SceneRefusal::Changed);
const GONE: ApiError = ApiError::Scene(SceneRefusal::UndoGone);

#[test]
fn a_split_is_taken_back_whole() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    mark(&mut ws, &scene, "The lamp", "fix");
    mark(&mut ws, &scene, "came.\n\nThe lamp", "cut");
    let before = view(&ws);
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    undo(&mut ws, &made).unwrap();
    assert!(view(&ws) == before, "as if it never happened");
    assert!(view(&reopened(&ws)) == before, "on disk too");
    assert_eq!(undo(&mut ws, &made), Err(GONE), "once");
}

#[test]
fn a_merge_is_taken_back_whole_with_links_and_marks() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[The crossing]] first.");
    mark(&mut ws, &note, "[[The crossing]] first", "check");
    mark(&mut ws, &second, "She waited.", "good");
    let before = view(&ws);
    let made = merge(&mut ws, &first, &second).unwrap();
    assert!(view(&ws) != before);
    undo(&mut ws, &made).unwrap();
    assert!(view(&ws) == before, "as if it never happened");
}

#[test]
fn nothing_typed_since_is_ever_undone() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    write(&mut ws, &made["new"], "The lamp went out. Then this.");
    assert_eq!(undo(&mut ws, &made), Err(CHANGED));
    ok(&mut ws, "page.trash", json!({"id": made["new"]}));
    assert_eq!(undo(&mut ws, &made), Err(CHANGED), "edited, then trashed");
    let (first, second) = {
        let mut other = fresh();
        let pair = two(&mut other);
        ws = other;
        pair
    };
    let made = merge(&mut ws, &first, &second).unwrap();
    write(&mut ws, &first, "Another text.");
    assert_eq!(undo(&mut ws, &made), Err(CHANGED));
    assert_eq!(page(&ws, &first).body, "Another text.");
}

#[test]
fn a_page_moved_since_stays_where_it_is_and_an_edited_link_page_as_it_is() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[The crossing]].");
    let made = merge(&mut ws, &first, &second).unwrap();
    write(&mut ws, &note, "Rewritten since.");
    let book = id_of(&ws, "My Book");
    let elsewhere = create(&mut ws, "chapter", "Chapter 2", &book);
    ok(
        &mut ws,
        "page.move",
        json!({"id": first, "parent": elsewhere, "before": null}),
    );
    undo(&mut ws, &made).unwrap();
    assert_eq!(json!(page(&ws, &first).meta.parent), elsewhere);
    assert_eq!(chapter(&mut ws), ["The crossing"], "back in its chapter");
    assert_eq!(page(&ws, &note).body, "Rewritten since.");
}

#[test]
fn only_the_last_one_until_the_vault_locks() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "One.\n\nTwo.\n\nThree.");
    let older = split_at(&mut ws, &scene, "Three").unwrap();
    let newer = split_at(&mut ws, &scene, "Two").unwrap();
    assert_eq!(undo(&mut ws, &older), Err(GONE));
    let mut later = reopened(&ws);
    assert_eq!(undo(&mut later, &newer), Err(GONE));
    undo(&mut ws, &newer).unwrap();
}

#[test]
fn pages_put_under_the_new_scene_stop_the_undo() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    create(&mut ws, "note", "Under", &made["new"]);
    assert_eq!(undo(&mut ws, &made), Err(CHANGED));
}
