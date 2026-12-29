//! The continuity check at its edges: birth and death days, the same hour, the first time a
//! name appears, the trash, and the last fifth of the manuscript.

use serde_json::{Value, json};

use crate::tests::continuity::{findings, of, pair};
use crate::tests::facts::{date, save};
use crate::tests::{Ws, create, fresh, id_of, ok, write};

/// Iris, alive from day 10 to day 20, named by Scene 1 with `body`.
fn iris(body: &str) -> (Ws, Value, Value) {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    date(&mut ws, &iris, 10, 20);
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, body);
    (ws, iris, scene)
}

fn lives(ws: &mut Ws) -> Vec<Value> {
    let mut found = findings(ws);
    found.retain(|it| it["kind"] == "after_death" || it["kind"] == "before_birth");
    found
}

#[test]
fn a_scene_on_the_day_of_a_birth_or_a_death_is_fine_and_one_day_off_is_not() {
    let (mut ws, _, scene) = iris("Iris waits.");
    for (first, last, expected) in [
        (9, 9, Some(("before_birth", "Day 11"))),
        (3, 9, Some(("before_birth", "Day 11"))),
        (3, 10, None),
        (10, 10, None),
        (20, 20, None),
        (20, 30, None),
        (21, 21, Some(("after_death", "Day 21"))),
    ] {
        date(&mut ws, &scene, first, last);
        let found = lives(&mut ws);
        let found: Vec<(&str, &str)> = found
            .iter()
            .map(|it| {
                (
                    it["kind"].as_str().unwrap(),
                    it["other_when"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(found, Vec::from_iter(expected), "{first} to {last}");
    }
}

#[test]
fn a_finding_opens_the_first_place_that_names_the_character_linked_or_not() {
    for (body, at, shown) in [
        ("Ask Iris, then [[Iris|her]].", 4, "Iris"),
        ("Ask [[Iris|her]], then Iris.", 4, "her"),
        ("Iris and Iris.", 0, "Iris"),
        ("[[Iris|She]] and [[Iris]].", 0, "She"),
    ] {
        let (mut ws, _, scene) = iris(body);
        date(&mut ws, &scene, 30, 30);
        let found = lives(&mut ws);
        assert_eq!(found.len(), 1, "one per scene and character: {body}");
        assert_eq!(
            (&found[0]["at"], &found[0]["excerpt"]["found"]),
            (&json!(at), &json!(shown))
        );
    }
}

#[test]
fn nobody_in_the_trash_and_no_scene_in_it_is_reported() {
    for trashed in [false, true] {
        let (mut ws, iris, scene) = iris("Iris waits.");
        date(&mut ws, &scene, 30, 30);
        assert_eq!(lives(&mut ws).len(), 1);
        let id = if trashed { iris } else { scene };
        ok(&mut ws, "page.trash", json!({"id": id}));
        assert_eq!(lives(&mut ws), Vec::<Value>::new());
    }
}

#[test]
fn two_scenes_at_the_same_hour_are_in_order_and_an_earlier_hour_is_not() {
    let mut ws = fresh();
    let (one, chapter) = (id_of(&ws, "Scene 1"), id_of(&ws, "Chapter 1"));
    let two = create(&mut ws, "scene", "Scene 2", &chapter);
    let at = |time: &str| json!({"start": {"day": 4, "time": time}});
    save(&mut ws, &one, |meta| meta["story_date"] = at("9:15"));
    save(&mut ws, &two, |meta| meta["story_date"] = at("9:15"));
    assert!(of(&mut ws, "out_of_order").is_empty(), "the same minute");
    save(&mut ws, &two, |meta| meta["story_date"] = at("9:14"));
    assert_eq!(of(&mut ws, "out_of_order"), [pair("Scene 2", "Scene 1")]);
}

#[test]
fn an_open_setup_is_late_from_the_first_page_of_the_last_fifth() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let text = "The rain fell. A key lay under the mat.";
    let quote = "A key lay";
    let from = text.find(quote).unwrap();
    for n in 2..=8 {
        let scene = create(&mut ws, "scene", &format!("Scene {n}"), &chapter);
        write(&mut ws, &scene, text);
        let args = json!({"page": scene, "from": from, "to": from + quote.len(),
            "kind": "setup", "note": "The key"});
        ok(&mut ws, "mark.add", args);
    }
    assert_eq!(
        of(&mut ws, "open_setup"),
        [pair("Scene 7", ""), pair("Scene 8", "")],
        "the ninth and tenth of ten pages"
    );
    let found = findings(&mut ws);
    assert_eq!(found[0]["name"], "The key", "its label");
    assert_eq!(found[0]["at"], from, "opens at the passage");
    let excerpt = json!({"before": "The rain fell. ", "found": quote, "after": " under the mat."});
    assert_eq!(found[0]["excerpt"], excerpt);
}

#[test]
fn a_conflict_copy_of_a_character_is_not_reported_a_second_time() {
    let (mut ws, iris, scene) = iris("Then [[the keeper]] and Iris came.");
    date(&mut ws, &scene, 30, 30);
    save(&mut ws, &iris, |meta| {
        meta["aliases"] = json!(["the keeper"]);
    });
    let id = serde_json::from_value(iris).unwrap();
    let version: wa_domain::Page = ws.store().pages[&id].clone();
    let copy = wa_domain::PageId::from_bytes([0; 16]);
    let now = crate::tests::NOW;
    assert!(ws.add_conflict_copy(copy, version, now).unwrap());
    assert_eq!(lives(&mut ws).len(), 1, "one character, one finding");
}
