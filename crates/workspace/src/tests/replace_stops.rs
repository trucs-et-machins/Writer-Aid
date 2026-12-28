//! A replacement stopped at any file: full disk, or the app gone (ADR 0039).

use serde_json::{Value, json};
use wa_domain::Page;

use super::replace::{everywhere, find, run, ticks};
use super::replace_undo::{undo, view, world};
use super::{Ws, fresh, reopened};

/// Files written for the three pages of `world`: three snapshots, three pages, two marks.
const FILES: usize = 8;

fn same(a: &Page, b: &Page) -> bool {
    (&a.body, &a.meta.title) == (&b.body, &b.meta.title)
}

/// Each page on disk is whole, old or new; a new one has its snapshot.
fn assert_whole(ws: &Ws, before: &Ws, after: &Ws) -> usize {
    let mut changed = 0;
    for (id, old) in &before.state.pages {
        let (now, new) = (&ws.state.pages[id], &after.state.pages[id]);
        if same(old, now) {
            continue;
        }
        assert!(same(new, now), "half a page");
        let mut kept = ws.state.snapshots.values();
        assert!(
            kept.any(|it| it.page == *id && it.body == old.body && it.meta.title == old.meta.title),
            "no way back"
        );
        changed += 1;
    }
    changed
}

/// `ws` opened again over a store that holds everything.
fn full(ws: &Ws) -> Ws {
    let held = ws.store().loaded();
    let mut again = reopened(ws);
    let store = again.store_mut();
    store.pages = held.pages.into_iter().map(|it| (it.id, it)).collect();
    store.marks = held.marks.into_iter().map(|it| (it.id(), it)).collect();
    again
}

#[test]
fn stopped_at_any_file_every_page_is_whole_and_nothing_is_lost() {
    let mut before = fresh();
    world(&mut before);
    let what = everywhere("Iris", "Maeve");
    let pages = ticks(&find(&mut before, &what));
    let mut after = reopened(&before);
    let done = run(&mut after, &what, &pages);
    assert_eq!(after.store().writes, FILES, "{done}");
    for stop in 0..FILES {
        let mut ws = full(&before);
        let start = view(&ws);
        ws.store_mut().accept_only = Some(stop);
        let answer = run(&mut ws, &what, &pages);
        let disk = reopened(&ws);
        let changed = assert_whole(&disk, &before, &after);
        assert_eq!(answer["pages"], changed, "the truth, stopped at {stop}");
        let skipped = answer["skipped"].as_array().unwrap();
        assert_eq!(skipped.len(), 3 - changed);
        assert!(skipped.iter().all(|it| it["why"] == "not_saved"));
        assert_eq!(view(&disk), view(&ws), "memory is what the disk says");
        ws.store_mut().accept_only = None;
        if changed > 0 {
            undo(&mut ws, &answer).unwrap();
        }
        assert_eq!(view(&ws), start, "taken back, stopped at {stop}");
    }
}

#[test]
fn an_undo_that_stops_can_be_asked_again() {
    let mut ws = fresh();
    world(&mut ws);
    let start = view(&ws);
    let what = everywhere("Iris", "Maeve");
    for stop in 0..5 {
        let pages = ticks(&find(&mut ws, &what));
        let done = run(&mut ws, &what, &pages);
        ws.store_mut().accept_only = Some(stop);
        let part = undo(&mut ws, &done).unwrap();
        assert_eq!(part["again"], true, "{stop}");
        ws.store_mut().accept_only = None;
        let undone = undo(&mut ws, &done).unwrap();
        assert_eq!(undone["again"], false, "{stop}");
        assert_eq!(view(&ws), start);
    }
}

#[test]
fn a_mark_that_cannot_be_saved_does_not_stop_the_text() {
    let mut ws = fresh();
    world(&mut ws);
    let start = view(&ws);
    let marks: Vec<_> = ws.state.marks.keys().copied().collect();
    ws.store_mut().refuse_marks.extend(marks);
    let what = everywhere("Iris", "Maeve");
    let pages = ticks(&find(&mut ws, &what));
    let done = run(&mut ws, &what, &pages);
    assert_eq!(
        (&done["pages"], &done["marks_behind"]),
        (&json!(3), &Value::Bool(true))
    );
    undo(&mut ws, &done).unwrap();
    assert_eq!(view(&ws), start);
}

#[test]
fn one_mark_that_cannot_be_saved_stops_neither_the_others_nor_the_undo() {
    let mut ws = fresh();
    let [first, _] = world(&mut ws);
    let other = super::marks::mark(&mut ws, &first, "Iris came.", "cut");
    let start = view(&ws);
    let what = everywhere("Iris", "Maeve");
    let pages = ticks(&find(&mut ws, &what));
    let done = run(&mut ws, &what, &pages);
    ws.store_mut().refuse_marks.insert(other);
    let part = undo(&mut ws, &done).unwrap();
    assert_eq!(
        (&part["pages"], &part["marks_behind"]),
        (&json!(3), &json!(true))
    );
    assert_eq!(view(&ws).0, start.0, "every page is back");
    ws.store_mut().refuse_marks.clear();
    assert_eq!(undo(&mut ws, &done).unwrap()["again"], false);
    assert_eq!(view(&ws), start);
}
