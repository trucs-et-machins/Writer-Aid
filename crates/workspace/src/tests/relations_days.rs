//! Days of relationships: which hold in a scene, both days included, and what a save
//! refuses (ADR 0038).

use serde_json::{Value, json};
use wa_domain::{MAX_DAY, Relation, RelationId, RelationRecord};

use super::facts::date;
use super::facts_lens::relate;
use super::{Ws, call, create, fresh, id_of, ok, titles, write};

/// Mira and Bram, named by Scene 1, married from day 10 to day 20.
fn married() -> (Ws, Value, Value, RelationId) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Mira and Bram.");
    let mira = create(&mut ws, "character", "Mira", &Value::Null);
    let bram = create(&mut ws, "character", "Bram", &Value::Null);
    let id = relate(&mut ws, &mira, &bram, &(json!(10), json!(20)));
    (ws, mira, bram, serde_json::from_value(id).unwrap())
}

/// The sheets the lens lists with the scene on `first..=last`.
fn then(ws: &mut Ws, first: i64, last: i64) -> Value {
    let scene = id_of(ws, "Scene 1");
    date(ws, &scene, first, last);
    ok(ws, "timeline.lens", json!({"id": scene}))["then"].clone()
}

fn alter(ws: &mut Ws, id: RelationId, change: impl FnOnce(&mut Relation)) {
    let mut relation = ws.relations().get(id).unwrap().clone();
    change(&mut relation);
    ws.relations()
        .apply(RelationRecord::Live(Box::new(relation)));
}

#[test]
fn a_relationship_holds_on_its_first_and_its_last_day() {
    let (mut ws, ..) = married();
    for (first, last, began, ends) in [
        (10, 10, json!("Day 11"), Value::Null),
        (20, 20, Value::Null, json!("Day 21")),
        (15, 15, Value::Null, Value::Null),
        (5, 25, json!("Day 11"), json!("Day 21")),
    ] {
        let seen = then(&mut ws, first, last);
        let tie = &seen[0]["relations"][0];
        assert_eq!((&tie["began"], &tie["ends"]), (&began, &ends), "{first}");
    }
    assert_eq!(then(&mut ws, 9, 9), json!([]), "the day before");
    assert_eq!(then(&mut ws, 21, 21), json!([]), "the day after");
}

#[test]
fn it_shows_under_both_sheets_with_each_ones_words() {
    let (mut ws, mira, _bram, _id) = married();
    let seen = then(&mut ws, 15, 15);
    assert_eq!(titles(&seen, "page"), ["Bram", "Mira"]);
    let of = |at: usize| {
        let tie = &seen[at]["relations"][0];
        (tie["title"].as_str(), tie["role"].as_str())
    };
    assert_eq!(of(0), (Some("Mira"), Some("married to")));
    assert_eq!(of(1), (Some("Bram"), Some("spouse of")));
    let args = json!({"page": mira, "scene": id_of(&ws, "Scene 1")});
    let sheet = ok(&mut ws, "sheet.as_of", args)["sheet"].clone();
    assert_eq!(
        sheet["relations"], seen[1]["relations"],
        "and as of the scene"
    );
}

#[test]
fn an_open_side_has_no_limit_and_no_days_at_all_is_not_listed() {
    let (mut ws, _mira, _bram, id) = married();
    alter(&mut ws, id, |it| it.start = None);
    assert_eq!(then(&mut ws, -500, -500).as_array().unwrap().len(), 2);
    alter(&mut ws, id, |it| (it.start, it.end) = (Some(10), None));
    assert_eq!(then(&mut ws, 500, 500).as_array().unwrap().len(), 2);
    alter(&mut ws, id, |it| it.start = None);
    assert_eq!(then(&mut ws, 15, 15), json!([]), "undated");
}

#[test]
fn a_conflict_version_or_an_end_in_the_trash_is_not_listed() {
    let (mut ws, _mira, bram, id) = married();
    alter(&mut ws, id, |it| it.conflict = true);
    assert_eq!(then(&mut ws, 15, 15), json!([]), "a version that lost");
    alter(&mut ws, id, |it| it.conflict = false);
    ok(&mut ws, "page.trash", json!({"id": bram}));
    assert_eq!(then(&mut ws, 15, 15), json!([]), "Bram is in the trash");
}

#[test]
fn an_end_before_the_start_or_a_day_out_of_range_is_refused() {
    let (mut ws, mira, bram, _id) = married();
    let before = ws.store().relations.len();
    for (start, end) in [
        (json!(10), json!(9)),
        (json!(MAX_DAY + 1), Value::Null),
        (Value::Null, json!(-MAX_DAY - 1)),
        (json!(i64::MIN), Value::Null),
    ] {
        let draft = json!({"from": mira, "to": bram, "label": "a", "back": "b", "note": "",
            "start": start, "end": end});
        let args = json!({"id": null, "base": null, "draft": draft});
        assert!(call(&mut ws, "relation.save", args).is_err(), "{draft}");
    }
    assert_eq!(ws.store().relations.len(), before, "nothing stored");
    relate(&mut ws, &mira, &bram, &(json!(9), json!(9)));
}

#[test]
fn old_days_that_are_wrong_stay_editable_until_they_change() {
    let (mut ws, mira, _bram, id) = married();
    alter(&mut ws, id, |it| (it.start, it.end) = (Some(30), Some(20)));
    let rows = ok(&mut ws, "relation.list", json!({"page": mira}));
    let base = rows[0]["draft"].clone();
    let mut draft = base.clone();
    draft["end"] = json!(25);
    let args = json!({"id": id, "base": base, "draft": draft});
    let refused = call(&mut ws, "relation.save", args);
    assert!(refused.is_err(), "a changed day is checked");
    draft["end"] = base["end"].clone();
    draft["note"] = json!("At the harbour.");
    ok(
        &mut ws,
        "relation.save",
        json!({"id": id, "base": base, "draft": draft}),
    );
    assert_eq!(ws.relations().get(id).unwrap().note, "At the harbour.");
}
