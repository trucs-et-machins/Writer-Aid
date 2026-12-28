//! The darlings jar: what a text save keeps, and what leaves the jar again (ADR 0037).

use serde_json::{Value, json};

use super::{NOW, Ws, call, fresh, id_of, ok, write};

/// `n` made-up words, the same for the same `name`.
pub(super) fn words(name: &str, n: usize) -> String {
    let all: Vec<String> = (0..n).map(|i| format!("{name}{i}")).collect();
    format!("{}.", all.join(" "))
}

pub(super) fn page(parts: &[&str]) -> String {
    parts.join("\n\n")
}

/// The texts in the jar, newest first.
pub(super) fn jar(ws: &mut Ws) -> Vec<String> {
    let list = ok(ws, "cut.list", json!(null));
    let cuts = list["cuts"].as_array().unwrap().iter();
    cuts.map(|cut| cut["text"].as_str().unwrap().to_owned())
        .collect()
}

/// A scene holding three paragraphs of 60 words, named a, b and c.
pub(super) fn scene() -> (Ws, Value, [String; 3]) {
    let mut ws = fresh();
    ws.cuts().tick(NOW).unwrap();
    let id = id_of(&ws, "Scene 1");
    let parts = ["a", "b", "c"].map(|name| words(name, 60));
    let [a, b, c] = &parts;
    write(&mut ws, &id, &page(&[a, b, c]));
    (ws, id, parts)
}

#[test]
fn a_cut_is_kept_and_names_its_scene() {
    let (mut ws, id, [a, b, c]) = scene();
    let saved = write(&mut ws, &id, &page(&[&a, &c]));
    assert_eq!(saved["cut"], "kept", "the writer can be told");
    let list = ok(&mut ws, "cut.list", json!(null));
    let cut = &list["cuts"][0];
    assert_eq!(cut["text"], b.as_str());
    assert_eq!(cut["title"], "Scene 1");
    assert_eq!(cut["under"], "Chapter 1");
    assert_eq!((&cut["now"], &cut["words"]), (&json!("here"), &json!(60)));
    assert_eq!(cut["days_left"], 90);
    let later = write(&mut ws, &id, &page(&[&a, &c, "More."]));
    assert_eq!(later.get("cut"), None, "typing is no news");
}

#[test]
fn undo_takes_it_out_and_redo_puts_it_back_in() {
    let (mut ws, id, [a, b, c]) = scene();
    for _ in 0..2 {
        write(&mut ws, &id, &page(&[&a, &c]));
        assert_eq!(jar(&mut ws), [b.as_str()], "cut");
        write(&mut ws, &id, &page(&[&a, &b, &c]));
        assert_eq!(jar(&mut ws).len(), 0, "undone");
    }
}

#[test]
fn a_passage_moved_to_another_page_leaves_the_jar() {
    let (mut ws, id, [a, b, c]) = scene();
    let other = super::create(&mut ws, "scene", "Scene 2", &json!(null));
    write(&mut ws, &id, &page(&[&a, &c]));
    assert_eq!(jar(&mut ws).len(), 1, "between cut and paste");
    write(&mut ws, &other, &b);
    assert_eq!(jar(&mut ws).len(), 0, "pasted");
    write(&mut ws, &other, "");
    assert_eq!(jar(&mut ws), [b], "deleted there too");
}

#[test]
fn a_passage_copied_first_is_no_cut() {
    let (mut ws, id, [a, b, c]) = scene();
    let other = super::create(&mut ws, "scene", "Scene 2", &json!(null));
    write(&mut ws, &other, &b);
    write(&mut ws, &id, &page(&[&a, &c]));
    assert_eq!(jar(&mut ws).len(), 0);
}

#[test]
fn a_copy_in_the_trash_or_in_a_conflict_copy_does_not_count() {
    for conflict in [false, true] {
        let (mut ws, id, [a, b, c]) = scene();
        let other = super::create(&mut ws, "scene", "Scene 2", &json!(null));
        write(&mut ws, &other, &b);
        if conflict {
            let meta = json!({"title": "Scene 2", "status": null, "synopsis": "",
                "tags": ["conflict"], "aliases": [], "fields": {}});
            ok(
                &mut ws,
                "page.save_details",
                json!({"id": other, "meta": meta}),
            );
        } else {
            ok(&mut ws, "page.trash", json!({"id": other}));
        }
        write(&mut ws, &id, &page(&[&a, &c]));
        assert_eq!(jar(&mut ws), [b], "conflict: {conflict}");
    }
}

#[test]
fn a_held_backspace_is_one_growing_cut() {
    let (mut ws, id, [a, b, _]) = scene();
    let mut text = page(&[&a, &b]);
    write(&mut ws, &id, &text);
    ok(&mut ws, "cut.empty", json!(null));
    while text.len() > a.len() + 2 {
        text.truncate(text.len().saturating_sub(30).max(a.len() + 2));
        write(&mut ws, &id, &text);
    }
    assert_eq!(jar(&mut ws), [b], "one cut, whole");
    assert_eq!(ws.store().cuts.len(), 1, "one file");
}

#[test]
fn the_cut_is_written_before_the_page_and_never_twice() {
    let (mut ws, id, [a, b, c]) = scene();
    let base = page(&[&a, &b, &c]);
    ws.store_mut().accept_only = Some(1);
    for body in [page(&[&a, &c]), page(&[&a, &c, "More."])] {
        let args = json!({"id": id, "body": body, "base": base});
        call(&mut ws, "page.save_text", args).unwrap_err();
        assert_eq!(jar(&mut ws), [b.as_str()], "in the jar");
        let held = &ws.store().pages[&super::pid(&ws, "Scene 1")];
        assert_eq!(held.body, base, "and still on the page");
    }
    ws.store_mut().accept_only = None;
    write(&mut ws, &id, &page(&[&a, &c, "More."]));
    assert_eq!(jar(&mut ws), [b], "sent again, one cut");
}

#[test]
fn a_cut_leaves_only_after_the_page_that_holds_it_is_stored() {
    let (mut ws, id, [a, b, c]) = scene();
    let base = page(&[&a, &c]);
    write(&mut ws, &id, &base);
    ws.store_mut().accept_only = Some(0);
    let args = json!({"id": id, "body": page(&[&a, &b, &c]), "base": base});
    call(&mut ws, "page.save_text", args).unwrap_err();
    assert_eq!(jar(&mut ws), [b]);
}

#[test]
fn a_jar_that_cannot_be_written_never_stops_a_save() {
    let (mut ws, id, [a, _, c]) = scene();
    ws.store_mut().refuse_cuts = true;
    let saved = write(&mut ws, &id, &page(&[&a, &c]));
    assert_eq!(saved["cut"], "failed", "the writer is told");
    let page_now = &ws.store().pages[&super::pid(&ws, "Scene 1")];
    assert_eq!(page_now.body, page(&[&a, &c]), "the page is saved");
}

#[test]
fn a_page_purged_elsewhere_keeps_its_cut_with_the_new_page() {
    let (mut ws, id, [a, b, c]) = scene();
    let base = page(&[&a, &b, &c]);
    let gone = super::pid(&ws, "Scene 1");
    ws.bury(gone, NOW).unwrap();
    let args = json!({"id": id, "body": page(&[&a, &c]), "base": base});
    let saved = ok(&mut ws, "page.save_text", args);
    let list = ok(&mut ws, "cut.list", json!(null));
    assert_eq!(list["cuts"][0]["text"], b.as_str());
    assert_eq!(list["cuts"][0]["page"], saved["moved_to"], "the new page");
}

#[test]
fn turned_off_nothing_new_is_kept_and_undo_still_works() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    ws.cuts().set_keep(false);
    write(&mut ws, &id, &a);
    assert_eq!(jar(&mut ws), [b.as_str()], "only the older one");
    write(&mut ws, &id, &page(&[&a, &b]));
    assert_eq!(jar(&mut ws).len(), 0, "back in the page");
}
