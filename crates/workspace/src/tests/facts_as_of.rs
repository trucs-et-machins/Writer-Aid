//! `sheet.as_of`: a sheet as it is in a scene, by day and never by time (ADR 0038).

use serde_json::{Value, json};
use wa_api::ApiError;

use super::facts::{date, mira, save, text};
use super::{Ws, call, create, fresh, id_of, ok};

/// Mira, grey-eyed from day 14, and Scene 1, which says so, dated `first..=last`.
fn seen_on(first: i64, last: i64) -> (Ws, Value, Value) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    date(&mut ws, &scene, first, last);
    (ws, who, scene)
}

fn as_of(ws: &mut Ws, page: &Value, scene: &Value) -> Value {
    ok(ws, "sheet.as_of", json!({"page": page, "scene": scene}))
}

/// The first fact on days `first..=last`: before, and what it becomes.
fn eyes(first: i64, last: i64) -> (Value, Value) {
    let (mut ws, who, scene) = seen_on(first, last);
    let fact = as_of(&mut ws, &who, &scene)["sheet"]["facts"][0].clone();
    assert_eq!(fact["label"], "eyes", "a field the sheet has not: its key");
    (fact["before"].clone(), fact["during"].clone())
}

#[test]
fn the_day_before_the_day_after_and_the_day_itself() {
    assert_eq!(eyes(13, 13), (json!("blue"), json!([])), "before");
    assert_eq!(eyes(15, 15), (json!("grey"), json!([])), "after");
    let change = json!([{"when": "Day 15 · evening", "value": "grey"}]);
    assert_eq!(
        eyes(14, 14),
        (json!("blue"), change.clone()),
        "its own scene"
    );
    for (first, last) in [(10, 14), (14, 20), (10, 20)] {
        let seen = eyes(first, last);
        assert_eq!(seen, (json!("blue"), change.clone()), "{first} to {last}");
    }
}

#[test]
fn an_early_scene_on_the_day_of_a_late_change_shows_both_values() {
    let (mut ws, who, scene) = seen_on(14, 14);
    save(&mut ws, &scene, |meta| {
        meta["story_date"] = json!({"start": {"day": 14, "time": "dawn"}});
    });
    let seen = as_of(&mut ws, &who, &scene);
    assert_eq!(seen["when"], "Day 15 · dawn");
    let fact = &seen["sheet"]["facts"][0];
    assert_eq!(fact["before"], "blue");
    assert_eq!(fact["during"][0]["value"], "grey", "times are not compared");
}

#[test]
fn an_undated_scene_shows_no_guess() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    let seen = as_of(&mut ws, &who, &scene);
    assert_eq!(seen["scene"]["title"], "Scene 1");
    assert_eq!(
        (&seen["when"], &seen["sheet"]),
        (&Value::Null, &Value::Null)
    );
}

#[test]
fn trashed_sheets_and_scenes_and_pages_off_the_binder_are_not_found() {
    let (mut ws, who, scene) = seen_on(14, 14);
    let note = create(&mut ws, "note", "Aside", &Value::Null);
    date(&mut ws, &note, 14, 14);
    let refused = |held: &mut Ws, page: &Value, from: &Value| {
        let answer = call(held, "sheet.as_of", json!({"page": page, "scene": from}));
        assert_eq!(answer, Err(ApiError::NotFound));
    };
    refused(&mut ws, &who, &note);
    ok(&mut ws, "page.trash", json!({"id": who}));
    refused(&mut ws, &who, &scene);
    ok(&mut ws, "page.restore", json!({"id": who}));
    ok(&mut ws, "page.trash", json!({"id": scene}));
    refused(&mut ws, &who, &scene);
}

#[test]
fn facts_come_in_sheet_order_and_blank_ones_only_when_they_change() {
    let (mut ws, who, scene) = seen_on(14, 14);
    save(&mut ws, &who, |meta| {
        meta["fields"] = json!({"zz-old": text("Kept"), "fear": text(" "), "want": text("Keys"),
            "groups": {"type": "links", "value": []}, "age": {"type": "number", "value": 31}});
        meta["field_changes"] = json!({
            "role": [{"from": {"day": 90}, "value": {"type": "choice", "value": "Minor"}}],
            "eyes": [{"from": {"day": 2}, "value": text("grey")}, {"from": {"day": 14}}]});
    });
    let seen = as_of(&mut ws, &who, &scene);
    let facts = seen["sheet"]["facts"].as_array().unwrap().iter();
    let facts: Vec<(&str, &Value)> = facts
        .map(|fact| (fact["label"].as_str().unwrap(), &fact["before"]))
        .collect();
    assert_eq!(
        facts,
        [
            ("Role", &Value::Null),
            ("Age", &json!("31")),
            ("Want", &json!("Keys")),
            ("eyes", &json!("grey")),
            ("zz-old", &json!("Kept"))
        ]
    );
    let ends = &seen["sheet"]["facts"][3]["during"][0];
    assert_eq!(ends["value"], Value::Null, "nothing known from then on");
}

#[test]
fn a_linked_page_in_the_trash_or_gone_is_said_never_left_out() {
    let (mut ws, who, scene) = seen_on(20, 20);
    let vale = create(&mut ws, "place", "Port Vale", &Value::Null);
    save(&mut ws, &who, |meta| {
        meta["fields"]["home"] = json!({"type": "link", "value": vale});
        meta["fields"]["groups"] = json!({"type": "links", "value": [vale]});
        meta["field_changes"]["home"] =
            json!([{"from": {"day": 20}, "value": {"type": "link", "value": vale}}]);
    });
    let homes = |held: &mut Ws| {
        let facts = as_of(held, &who, &scene)["sheet"]["facts"].clone();
        let (home, groups) = (&facts[0], &facts[1]);
        [
            &home["before"],
            &home["during"][0]["value"],
            &groups["before"],
        ]
        .map(|it| it.as_str().unwrap().to_owned())
    };
    assert_eq!(homes(&mut ws), ["Port Vale"; 3]);
    ok(&mut ws, "page.trash", json!({"id": vale}));
    assert_eq!(homes(&mut ws), ["Port Vale (in the trash)"; 3]);
    ok(&mut ws, "page.purge", json!({"id": vale}));
    assert_eq!(homes(&mut ws), ["(missing page)"; 3]);
}

#[test]
fn a_calendar_changed_later_changes_the_words_and_no_value() {
    let (mut ws, who, scene) = seen_on(14, 14);
    let calendar = json!({"months": [{"name": "Thaw", "days": 30}], "weekdays": [],
        "first_year": 312, "year_format": "#"});
    ok(&mut ws, "calendar.set", json!({"calendar": calendar}));
    let seen = as_of(&mut ws, &who, &scene);
    let fact = &seen["sheet"]["facts"][0];
    let when = fact["during"][0]["when"].as_str().unwrap();
    assert!(
        when.contains("15 Thaw") && when.ends_with("· evening"),
        "{when}"
    );
    assert!(seen["when"].as_str().unwrap().contains("15 Thaw"));
    assert_eq!(
        (&fact["before"], &fact["during"][0]["value"]),
        (&json!("blue"), &json!("grey"))
    );
}
