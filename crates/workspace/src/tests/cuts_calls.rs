//! The days of the darlings jar and the calls of its screen (ADR 0037).

use serde_json::json;
use wa_domain::CutDays;

use super::cuts::{jar, page, scene};
use super::{DAY, at, call, call_at, ok, write};

#[test]
fn a_cut_goes_after_ninety_days_of_use_whatever_the_clock_says() {
    let (mut ws, id, [a, _, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    for day in [4_000, 1, -9_000, 4_000, 1] {
        ws.cuts().tick(at(day * DAY)).unwrap();
    }
    let list = ok(&mut ws, "cut.list", json!(null));
    assert_eq!(list["cuts"][0]["days_left"], 87, "three new dates");
    for day in 2..88 {
        ws.cuts().tick(at(day * DAY)).unwrap();
    }
    assert_eq!(jar(&mut ws).len(), 1, "the last day");
    ws.cuts().tick(at(88 * DAY)).unwrap();
    assert!(
        jar(&mut ws).is_empty() && ws.store().cuts.is_empty(),
        "over"
    );
}

#[test]
fn a_lost_count_keeps_every_cut() {
    let (mut ws, id, [a, _, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    let mut old: Vec<_> = ws.store().cuts.values().cloned().collect();
    old[0].day = 500;
    ws.cuts().open(old.clone(), None, 2);
    ws.cuts().tick(at(DAY)).unwrap();
    let list = ok(&mut ws, "cut.list", json!(null));
    assert_eq!(list["cuts"][0]["days_left"], 90);
    assert_eq!(list["unreadable"], 2);
    ws.cuts().open(old, Some(CutDays::default()), 0);
    ws.cuts().tick(at(DAY)).unwrap();
    assert_eq!(jar(&mut ws).len(), 1, "a count started over");
}

#[test]
fn put_back_answers_the_place_or_the_end() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    let cut = ok(&mut ws, "cut.list", json!(null))["cuts"][0]["id"].clone();
    let mut now = page(&[&a, &c]);
    let spot = ok(&mut ws, "cut.place", json!({"id": cut, "body": now}));
    assert_eq!(spot["sure"], true);
    let at = usize::try_from(spot["at"].as_u64().unwrap()).unwrap();
    now.insert_str(at, spot["insert"].as_str().unwrap());
    assert_eq!(now, page(&[&a, &b, &c]), "the page as it was");
    let end = ok(&mut ws, "cut.place", json!({"id": cut, "body": "New."}));
    assert_eq!(
        end,
        json!({"at": 4, "insert": format!("\n\n{b}"), "sure": false})
    );
}

#[test]
fn kept_as_a_note_it_leaves_the_jar_once_the_note_is_stored() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    let cut = ok(&mut ws, "cut.list", json!(null))["cuts"][0]["id"].clone();
    ws.store_mut().accept_only = Some(0);
    call(&mut ws, "cut.to_note", json!({"id": cut})).unwrap_err();
    assert_eq!(jar(&mut ws).len(), 1, "not stored: still here");
    ws.store_mut().accept_only = None;
    let note = ok(&mut ws, "cut.to_note", json!({"id": cut}));
    let view = ok(&mut ws, "page.get", json!({"id": note}));
    assert_eq!(view["page"]["body"], b.as_str());
    assert_eq!(view["page"]["meta"]["kind"], "note");
    assert_eq!(jar(&mut ws).len(), 0);
    call_at(&mut ws, "cut.to_note", json!({"id": cut}), at(1)).unwrap_err();
}

#[test]
fn delete_and_empty_leave_no_file() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &c]));
    write(&mut ws, &id, &a);
    assert_eq!(jar(&mut ws).len(), 1, "one run, one cut");
    write(&mut ws, &id, &page(&[&a, &b, &c, "x"]));
    write(&mut ws, &id, &page(&[&a, &c, "x"]));
    let cut = ok(&mut ws, "cut.list", json!(null))["cuts"][0]["id"].clone();
    ok(&mut ws, "cut.delete", json!({"id": cut}));
    assert_eq!(ws.store().cuts.len(), 0, "one");
    write(&mut ws, &id, "x");
    ok(&mut ws, "cut.empty", json!(null));
    assert!(ws.store().cuts.is_empty() && jar(&mut ws).is_empty(), "all");
}
