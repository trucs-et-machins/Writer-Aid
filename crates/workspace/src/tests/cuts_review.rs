//! The darlings jar: cases an independent review found (ADR 0037).

use serde_json::json;

use super::cuts::{jar, page, scene, words};
use super::{DAY, at, call, call_at, ok, write};

#[test]
fn a_cut_beside_a_light_revision_in_one_save_is_kept() {
    let (mut ws, id, [a, b, _]) = scene();
    let rest = words("r", 300);
    write(&mut ws, &id, &page(&[&a, &b, &rest]));
    ok(&mut ws, "cut.empty", json!(null));
    let revised: Vec<String> = rest
        .split(' ')
        .enumerate()
        .map(|(i, w)| {
            if i % 15 == 7 {
                "changed".to_owned()
            } else {
                w.to_owned()
            }
        })
        .collect();
    let saved = write(&mut ws, &id, &page(&[&a, &revised.join(" ")]));
    let held = jar(&mut ws);
    assert!(
        held.iter().any(|t| t.contains(&b)),
        "news {:?}, jar {}",
        saved.get("cut"),
        held.len()
    );
}

#[test]
fn a_cut_made_today_has_ninety_days_even_if_an_old_one_reads_the_same() {
    let (mut ws, id, [a, b, c]) = scene();
    let full = page(&[&a, &b, &c]);
    let snap = ok(&mut ws, "snapshot.take", json!({"id": id, "label": "x"}));
    write(&mut ws, &id, &page(&[&a, &c]));
    ok(&mut ws, "snapshot.restore", json!({"snapshot": snap}));
    for day in 1..88 {
        ws.cuts().tick(at(day * DAY)).unwrap();
    }
    let args = json!({"id": id, "body": page(&[&a, &c]), "base": full});
    call_at(&mut ws, "page.save_text", args, at(88 * DAY)).unwrap();
    let list = ok(&mut ws, "cut.list", json!(null));
    let left = list["cuts"][0]["days_left"].clone();
    ws.cuts().tick(at(90 * DAY)).unwrap();
    assert_eq!((left, jar(&mut ws).len()), (json!(90), 1), "two days later");
}

#[test]
fn undo_and_redo_of_part_of_a_run_make_no_duplicates() {
    let (mut ws, id, [a, _, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    write(&mut ws, &id, &a);
    assert_eq!(jar(&mut ws).len(), 1);
    for _ in 0..5 {
        write(&mut ws, &id, &page(&[&a, &c]));
        write(&mut ws, &id, &a);
    }
    let held = jar(&mut ws);
    assert_eq!(held.len(), 1);
}

#[test]
fn undoing_a_run_step_by_step_makes_no_new_cuts() {
    let (mut ws, id, _) = scene();
    let long = words("w", 400);
    let all: Vec<&str> = long.split(' ').collect();
    write(&mut ws, &id, &long);
    ok(&mut ws, "cut.empty", json!(null));
    let upto = |n: usize| all[..n].join(" ");
    for n in (10..400).rev().step_by(10) {
        write(&mut ws, &id, &upto(n));
    }
    assert_eq!(jar(&mut ws).len(), 1);
    for n in (20..340).step_by(10) {
        write(&mut ws, &id, &upto(n));
    }
    assert_eq!(jar(&mut ws).len(), 1);
}

#[test]
fn deleting_from_inside_a_comment_keeps_the_prose() {
    let (mut ws, id, [a, b, c]) = scene();
    write(
        &mut ws,
        &id,
        &format!("{a} %%ask Mara about it%% {b} %%check%% {c}"),
    );
    ok(&mut ws, "cut.empty", json!(null));
    write(&mut ws, &id, &format!("{a} %%ask%% {c}"));
    let held = jar(&mut ws);
    assert!(held.iter().any(|t| t.contains(&b)), "jar {}", held.len());
}

#[test]
fn kept_as_a_note_it_does_not_come_back_with_the_next_backspace() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &b]));
    let cut = ok(&mut ws, "cut.list", json!(null))["cuts"][0]["id"].clone();
    ok(&mut ws, "cut.to_note", json!({"id": cut}));
    write(&mut ws, &id, &page(&[&a, "b0 b1 b2 b3"]));
    let held = jar(&mut ws);
    assert!(
        !held.iter().any(|t| t.contains(&c)),
        "the note's text is in the jar again"
    );
}

#[test]
fn back_only_in_a_conflict_copy_it_stays() {
    let (mut ws, id, [a, b, c]) = scene();
    let gone = super::pid(&ws, "Scene 1");
    write(&mut ws, &id, &page(&[&a, &c]));
    ws.bury(gone, super::NOW).unwrap();
    let args = json!({"id": id, "body": page(&[&a, &b, &c]), "base": page(&[&a, &c])});
    call(&mut ws, "page.save_text", args).unwrap();
    assert_eq!(jar(&mut ws).len(), 1, "only a conflict copy holds it");
}

#[test]
fn a_run_undone_in_part_keeps_all_of_it_until_the_page_is_stored() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &b]));
    write(&mut ws, &id, &a);
    let whole = page(&[&b, &c]);
    assert_eq!(jar(&mut ws), [whole.as_str()]);
    ws.store_mut().accept_only = Some(0);
    let args = json!({"id": id, "body": page(&[&a, &b]), "base": a});
    call(&mut ws, "page.save_text", args).unwrap_err();
    assert_eq!(jar(&mut ws), [whole], "the page still lacks both");
    ws.store_mut().accept_only = None;
    write(&mut ws, &id, &page(&[&a, &b]));
    assert_eq!(jar(&mut ws), [c], "only what is still gone");
}
