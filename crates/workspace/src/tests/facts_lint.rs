//! `continuity.list`: a fact whose scene moved to other days (ADR 0038).

use serde_json::{Value, json};

use super::continuity::{findings, of, pair};
use super::facts::{date, mira, save, text};
use super::{Ws, fresh, id_of, ok};

/// Mira, grey-eyed from day 14 as Scene 1 says, and Scene 1 dated `first..=last`.
fn moved_to(first: i64, last: i64) -> (Ws, Value, Value) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    date(&mut ws, &scene, first, last);
    (ws, who, scene)
}

#[test]
fn a_scene_moved_off_the_day_of_its_change_is_a_check_on_the_sheet() {
    let (mut ws, who, _scene) = moved_to(20, 21);
    let found = findings(&mut ws);
    let found = found.iter().find(|it| it["kind"] == "fact_moved").unwrap();
    assert_eq!(found["page"]["title"], "Mira");
    assert_eq!(found["other"]["title"], "Scene 1");
    assert_eq!(found["severity"], "check");
    assert_eq!(found["name"], "eyes");
    assert_eq!(found["when"], "Day 15 · evening");
    assert_eq!(found["other_when"], "Day 21 – Day 22");
    let key = format!("fact:{}:eyes:0", who.as_str().unwrap());
    assert_eq!(found["key"], key);
}

#[test]
fn a_scene_that_covers_the_day_is_fine() {
    for (first, last) in [(14, 14), (10, 14), (14, 20)] {
        let (mut ws, ..) = moved_to(first, last);
        assert!(of(&mut ws, "fact_moved").is_empty(), "{first} to {last}");
    }
}

#[test]
fn undated_trashed_and_purged_scenes_are_not_reported() {
    let (mut ws, _who, scene) = moved_to(20, 20);
    save(&mut ws, &scene, |meta| meta["story_date"] = Value::Null);
    assert!(of(&mut ws, "fact_moved").is_empty(), "undated");
    date(&mut ws, &scene, 13, 13);
    assert_eq!(of(&mut ws, "fact_moved"), [pair("Mira", "Scene 1")]);
    ok(&mut ws, "page.trash", json!({"id": scene}));
    assert!(of(&mut ws, "fact_moved").is_empty(), "in the trash");
    ok(&mut ws, "page.purge", json!({"id": scene}));
    assert!(of(&mut ws, "fact_moved").is_empty(), "gone");
}

#[test]
fn trashed_sheets_and_conflict_copies_are_not_reported() {
    let (mut ws, who, _scene) = moved_to(20, 20);
    save(&mut ws, &who, |meta| meta["tags"] = json!(["conflict"]));
    assert!(of(&mut ws, "fact_moved").is_empty(), "a copy");
    save(&mut ws, &who, |meta| meta["tags"] = json!([]));
    ok(&mut ws, "page.trash", json!({"id": who}));
    assert!(of(&mut ws, "fact_moved").is_empty(), "in the trash");
}

#[test]
fn the_key_counts_changes_as_they_are_stored() {
    let (mut ws, who, scene) = moved_to(20, 20);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["eyes"] = json!([
            {"from": {"day": 30}, "value": text("green")},
            {"from": {"day": 14}, "value": text("grey"), "scene": scene}]);
    });
    let found = findings(&mut ws);
    let found = found.iter().find(|it| it["kind"] == "fact_moved").unwrap();
    assert!(found["key"].as_str().unwrap().ends_with(":eyes:1"));
}
