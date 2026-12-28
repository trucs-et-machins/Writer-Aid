//! `timeline.lens`: what is true then of the sheets a scene names, and whether an undated
//! scene wants a date (ADR 0038).

use serde_json::{Value, json};

use super::facts::{date, mira, save};
use super::{Ws, create, fresh, id_of, ok, titles, write};

fn lens(ws: &mut Ws) -> Value {
    let scene = id_of(ws, "Scene 1");
    ok(ws, "timeline.lens", json!({"id": scene}))
}

fn listed(ws: &mut Ws) -> Vec<String> {
    titles(&lens(ws)["then"], "page")
}

/// Scene 1 with `body`, dated day 14 when `dated`, and Mira.
fn scene(body: &str, dated: bool) -> (Ws, Value) {
    let mut ws = fresh();
    let id = id_of(&ws, "Scene 1");
    write(&mut ws, &id, body);
    let who = mira(&mut ws, &Value::Null);
    if dated {
        date(&mut ws, &id, 14, 14);
    }
    (ws, who)
}

pub(super) fn relate(ws: &mut Ws, from: &Value, to: &Value, days: &(Value, Value)) -> Value {
    let draft = json!({"from": from, "to": to, "label": "married to", "back": "spouse of",
        "note": "", "start": days.0, "end": days.1});
    let args = json!({"id": null, "base": null, "draft": draft});
    ok(ws, "relation.save", args)
}

#[test]
fn a_sheet_is_found_by_link_by_name_and_by_alias() {
    for body in ["[[Mira]] waits.", "Mira's lamp.", "The diver sinks."] {
        let (mut ws, who) = scene(body, true);
        save(&mut ws, &who, |meta| meta["aliases"] = json!(["the diver"]));
        assert_eq!(listed(&mut ws), ["Mira"], "{body}");
        assert_eq!(lens(&mut ws)["wants_date"], false, "it has one");
    }
    let (mut ws, who) = scene("", true);
    let id = id_of(&ws, "Scene 1");
    write(&mut ws, &id, &format!("[[@{}|she]]", who.as_str().unwrap()));
    assert_eq!(listed(&mut ws), ["Mira"], "by id");
    write(&mut ws, &id, "Miranda and the miracle.");
    assert!(listed(&mut ws).is_empty(), "whole words only");
}

#[test]
fn only_facts_that_change_are_listed() {
    let (mut ws, who) = scene("Mira meets Bram.", true);
    let bram = create(&mut ws, "character", "Bram", &Value::Null);
    let age = json!({"type": "number", "value": 31});
    save(&mut ws, &bram, |meta| meta["fields"]["age"] = age.clone());
    save(&mut ws, &who, |meta| meta["fields"]["age"] = age.clone());
    let then = lens(&mut ws)["then"].clone();
    assert_eq!(titles(&then, "page"), ["Mira"], "Bram never changes");
    let facts = then[0]["facts"].as_array().unwrap();
    assert_eq!(facts.len(), 1, "not her age");
    assert_eq!(facts[0]["during"][0]["value"], "grey");
}

#[test]
fn trashed_sheets_conflict_copies_and_notes_are_left_out() {
    let (mut ws, who) = scene("Mira waits.", true);
    save(&mut ws, &who, |meta| meta["tags"] = json!(["conflict"]));
    assert!(listed(&mut ws).is_empty(), "a conflict copy");
    save(&mut ws, &who, |meta| meta["tags"] = json!([]));
    assert_eq!(listed(&mut ws), ["Mira"]);
    ok(&mut ws, "page.trash", json!({"id": who}));
    assert!(listed(&mut ws).is_empty(), "in the trash");
    let note = create(&mut ws, "note", "Mira", &Value::Null);
    save(&mut ws, &note, |meta| {
        meta["field_changes"] = json!({"x": [{"from": {"day": 1}}]});
    });
    assert!(listed(&mut ws).is_empty(), "a note is no sheet");
}

#[test]
fn an_undated_scene_wants_a_date_only_for_a_sheet_it_would_show_more_of() {
    let (mut ws, who) = scene("Mira waits.", false);
    let seen = lens(&mut ws);
    assert_eq!(seen["wants_date"], true);
    assert_eq!((&seen["when"], &seen["then"]), (&Value::Null, &json!([])));
    save(&mut ws, &who, |meta| meta["field_changes"] = json!({}));
    assert_eq!(lens(&mut ws)["wants_date"], false, "nothing changes");
    let bram = create(&mut ws, "character", "Bram", &Value::Null);
    relate(&mut ws, &bram, &who, &(Value::Null, Value::Null));
    assert_eq!(lens(&mut ws)["wants_date"], false, "no days");
    relate(&mut ws, &bram, &who, &(json!(900), Value::Null));
    assert_eq!(lens(&mut ws)["wants_date"], true, "a dated relationship");
    let chapter = id_of(&ws, "Chapter 1");
    write(&mut ws, &chapter, "Mira waits.");
    let above = ok(&mut ws, "timeline.lens", json!({"id": chapter}));
    assert_eq!(above["wants_date"], false, "a chapter is no scene");
    let id = id_of(&ws, "Scene 1");
    ok(&mut ws, "page.trash", json!({"id": id}));
    assert_eq!(lens(&mut ws)["wants_date"], false, "in the trash");
}

#[test]
fn a_page_off_the_timeline_shows_nothing_as_true_then() {
    let (mut ws, _who) = scene("", true);
    let bram = create(&mut ws, "character", "Bram", &Value::Null);
    write(&mut ws, &bram, "Mira's friend.");
    date(&mut ws, &bram, 14, 14);
    let seen = ok(&mut ws, "timeline.lens", json!({"id": bram}));
    assert_eq!(seen["then"], json!([]));
}

#[test]
fn a_longer_name_does_not_also_name_a_sheet_with_a_shorter_one() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    date(&mut ws, &scene, 14, 14);
    let short = mira(&mut ws, &scene);
    let long = mira(&mut ws, &scene);
    save(&mut ws, &long, |meta| meta["title"] = json!("Mira Vos"));
    write(&mut ws, &scene, "Mira Vos came ashore.");
    let sheets = |held: &mut Ws| -> Vec<Value> {
        let shown = ok(held, "timeline.lens", json!({"id": scene}));
        let then = shown["then"].as_array().unwrap().iter();
        then.map(|it| it["page"]["id"].clone()).collect()
    };
    assert_eq!(sheets(&mut ws), std::slice::from_ref(&long));
    write(&mut ws, &scene, "Mira Vos met Mira.");
    assert_eq!(sheets(&mut ws), [short, long]);
}
