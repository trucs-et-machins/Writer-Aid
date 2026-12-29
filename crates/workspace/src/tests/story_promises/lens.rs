//! The story lens: the scenes just before and after in story time, and ages on the very day.

use serde_json::{Value, json};

use crate::tests::facts::date;
use crate::tests::{Ws, create, fresh, id_of, ok, write};

fn lens(ws: &mut Ws, id: &Value) -> Value {
    ok(ws, "timeline.lens", json!({"id": id}))
}

/// Maren, born on day 5, dead on day 405, linked from Scene 1.
fn maren(ws: &mut Ws) -> Value {
    let maren = create(ws, "character", "Maren", &Value::Null);
    date(ws, &maren, 5, 405);
    let scene = id_of(ws, "Scene 1");
    write(ws, &scene, "[[Maren]] waits.");
    maren
}

/// Her age in Scene 1 when it happens on `day`.
fn age(ws: &mut Ws, day: i64) -> Value {
    let scene = id_of(ws, "Scene 1");
    date(ws, &scene, day, day);
    lens(ws, &scene)["ages"][0]["age"].clone()
}

#[test]
fn ages_turn_on_the_birthday_and_stop_the_day_after_the_death() {
    let mut ws = fresh();
    let months = json!({"months": [{"name": "Thaw", "days": 30}, {"name": "Ember", "days": 10}]});
    ok(&mut ws, "calendar.set", json!({"calendar": months}));
    maren(&mut ws);
    for (day, expected) in [
        (4, "not born yet"),
        (5, "0 years"),
        (44, "0 years"),
        (45, "1 year"),
        (404, "9 years"),
        (405, "10 years"),
        (406, "no longer alive"),
    ] {
        assert_eq!(age(&mut ws, day), expected, "day {day}");
    }
}

#[test]
fn without_a_calendar_ages_count_days() {
    let mut ws = fresh();
    maren(&mut ws);
    for (day, expected) in [
        (4, "not born yet"),
        (5, "0 days"),
        (6, "1 day"),
        (7, "2 days"),
    ] {
        assert_eq!(age(&mut ws, day), expected, "day {day}");
    }
}

#[test]
fn someone_in_the_trash_has_no_age_in_a_scene() {
    let mut ws = fresh();
    let maren = maren(&mut ws);
    assert_eq!(age(&mut ws, 7), "2 days");
    ok(&mut ws, "page.trash", json!({"id": maren}));
    let scene = id_of(&ws, "Scene 1");
    assert_eq!(lens(&mut ws, &scene)["ages"], json!([]));
}

#[test]
fn neighbours_are_the_nearest_in_story_time_not_in_the_binder() {
    let mut ws = fresh();
    let (first, chapter) = (id_of(&ws, "Scene 1"), id_of(&ws, "Chapter 1"));
    date(&mut ws, &first, 20, 20);
    for (title, day) in [
        ("Far after", 90),
        ("Just before", 13),
        ("Far before", 1),
        ("Just after", 22),
    ] {
        let id = create(&mut ws, "scene", title, &chapter);
        date(&mut ws, &id, day, day);
    }
    let seen = lens(&mut ws, &first);
    for (side, title, days) in [("previous", "Just before", 7), ("next", "Just after", 2)] {
        let near = &seen[side];
        assert_eq!(
            (&near["page"]["title"], &near["days"]),
            (&json!(title), &json!(days))
        );
    }
}
