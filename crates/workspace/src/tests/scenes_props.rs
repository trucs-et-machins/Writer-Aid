//! Stopped at any write, a split, a merge or an undo never loses a word (ADR 0033).

use proptest::prelude::*;
use serde_json::{Value, json};

use super::marks::mark;
use super::scenes_merge::{merge, two};
use super::scenes_split::{split_at, whole};
use super::{MemoryStore, Workspace, Ws, call, create, fresh, id_of, me, ok, write};

/// The same vault, whose store takes only `writes` more files, as if the app stopped there.
fn stopping_after(ws: &Ws, writes: usize) -> Ws {
    let loaded = ws.store().loaded();
    let mut store = MemoryStore::default();
    for page in &loaded.pages {
        store.pages.insert(page.id, page.clone());
    }
    store.marks = ws.store().marks.clone();
    store.snapshots = ws.store().snapshots.clone();
    store.relations = ws.store().relations.clone();
    store.accept_only = Some(writes);
    Workspace::open(loaded, me(), "Desktop".to_owned(), store)
}

/// Every sentence is in the text of a page outside the trash, in memory and on disk, and
/// every mark is still there.
fn nothing_lost(ws: &Ws, at: usize) {
    for pages in [&ws.state.pages, &ws.store().pages] {
        for sentence in ["The rain fell", "Nobody came.", "The lamp", "She waited."] {
            let held = pages.values().filter(|page| page.meta.trashed.is_none());
            let found = held.filter(|page| page.body.contains(sentence)).count();
            assert!(found > 0, "{sentence} after {at} writes");
        }
    }
    assert_eq!(ws.state.marks.len(), ws.store().marks.len());
    assert!(
        ws.state.pages == ws.store().pages,
        "memory is what is stored"
    );
}

/// Runs `act` with a stop after 0, 1, 2… writes, until it goes through.
fn at_every_stop(ws: &Ws, act: impl Fn(&mut Ws) -> bool) {
    for writes in 0..40 {
        let mut stopped = stopping_after(ws, writes);
        let done = act(&mut stopped);
        nothing_lost(&stopped, writes);
        if done {
            assert!(writes > 2, "it did write");
            return;
        }
    }
    panic!("never went through");
}

fn split_ready() -> (Ws, Value) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    mark(&mut ws, &scene, "The lamp went", "fix");
    mark(&mut ws, &scene, "came.\n\nThe lamp", "cut");
    (ws, scene)
}

fn merge_ready() -> (Ws, Value, Value) {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    mark(&mut ws, &second, "The lamp went", "fix");
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[The crossing]].");
    (ws, first, second)
}

#[test]
fn a_split_stopped_anywhere_keeps_the_text() {
    let (ws, scene) = split_ready();
    at_every_stop(&ws, |ws| split_at(ws, &scene, "The lamp").is_ok());
}

#[test]
fn a_merge_stopped_anywhere_keeps_the_text() {
    let (ws, first, second) = merge_ready();
    at_every_stop(&ws, |ws| merge(ws, &first, &second).is_ok());
}

#[test]
fn an_undo_stopped_anywhere_keeps_the_text_and_can_be_tried_again() {
    let (split, scene) = split_ready();
    let (merged, first, second) = merge_ready();
    for writes in 0..40 {
        for start in [&split, &merged] {
            let mut ws = stopping_after(start, usize::MAX);
            let made = if core::ptr::eq(start, &raw const split) {
                split_at(&mut ws, &scene, "The lamp").unwrap()
            } else {
                merge(&mut ws, &first, &second).unwrap()
            };
            let undo = json!({"undo": made["undo"]});
            ws.store_mut().accept_only = Some(writes);
            let stopped = call(&mut ws, "scene.undo", undo.clone()).is_err();
            nothing_lost(&ws, writes);
            if stopped {
                ws.store_mut().accept_only = None;
                ok(&mut ws, "scene.undo", undo);
                nothing_lost(&ws, writes);
            }
        }
    }
}

#[test]
fn one_refused_write_takes_the_rest_back() {
    let (ws, scene) = split_ready();
    let mut ws = stopping_after(&ws, usize::MAX);
    let refused = *ws.state.marks.keys().next().unwrap();
    ws.store_mut().refuse_marks.insert(refused);
    split_at(&mut ws, &scene, "The lamp").expect_err("a mark was refused");
    let live = ws
        .state
        .pages
        .values()
        .filter(|it| it.meta.trashed.is_none());
    let texts = live.filter(|page| page.body.contains("The lamp")).count();
    assert_eq!(texts, 1, "the half-made scene is in the trash");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Any text cut anywhere and merged again differs at most by the blank space at the cut.
    #[test]
    fn split_then_merge_gives_the_text_back(body in "[ab é%\\[\\]\n]{0,24}", at in 0_usize..40) {
        let mut ws = fresh();
        let scene = id_of(&ws, "Scene 1");
        write(&mut ws, &scene, &body);
        let args = json!({"id": scene, "at": at, "base": body});
        let Ok(made) = call(&mut ws, "scene.split", args) else {
            return Ok(());
        };
        merge(&mut ws, &scene, &made["new"]).unwrap();
        let now = ws.state.pages[&super::pid(&ws, "Scene 1")].body.clone();
        let bare = |text: &str| text.split_whitespace().collect::<String>();
        prop_assert_eq!(bare(&now).replace('%', ""), bare(&body).replace('%', ""));
    }
}
