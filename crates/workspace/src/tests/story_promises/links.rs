//! What a page is linked from, loose ends, and which calendar a restore leaves in use.

use serde_json::{Value, json};
use wa_domain::PageId;

use crate::tests::{Ws, create, fresh, id_of, ok, write};

#[test]
fn a_backlink_shows_only_the_line_of_the_link() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    write(
        &mut ws,
        &scene,
        "The rain fell.\nThen [[Iris]] came.\nNight.",
    );
    let view = ok(&mut ws, "page.get", json!({"id": iris}));
    assert_eq!(view["backlinks"][0]["context"], "Then Iris came.");
}

#[test]
fn loose_ends_never_come_from_the_trash_or_the_dictionary() {
    let mut ws = fresh();
    let note = create(&mut ws, "note", "Names", &Value::Null);
    write(&mut ws, &note, "TK, chandler");
    ok(&mut ws, "dictionary.add", json!({"word": "TK"}));
    let rows = ok(&mut ws, "loose_ends.list", Value::Null);
    assert_eq!(rows.as_array().map(Vec::len), Some(1), "the note's: {rows}");
    ok(&mut ws, "page.trash", json!({"id": note}));
    assert_eq!(ok(&mut ws, "loose_ends.list", Value::Null), json!([]));
}

fn calendar(ws: &mut Ws, first_year: i64, base: &Value) -> Value {
    let months = json!({"months": [{"name": "Thaw", "days": 30}], "first_year": first_year});
    ok(
        ws,
        "calendar.set",
        json!({"calendar": months, "base": base}),
    )
}

/// Trashes and restores `id`; answers its tags after.
fn there_and_back(ws: &mut Ws, id: &Value) -> Vec<String> {
    ok(ws, "page.trash", json!({"id": id}));
    ok(ws, "page.restore", json!({"id": id}));
    let id: PageId = serde_json::from_value(id.clone()).unwrap();
    let page = &ws.store().pages[&id];
    assert_eq!(page.meta.trashed, None, "back");
    page.meta.tags.clone()
}

#[test]
fn a_restore_puts_the_only_calendar_back_in_use_and_flags_no_other_page() {
    let mut ws = fresh();
    let plain = ok(&mut ws, "calendar.get", Value::Null)["calendar"].clone();
    let used = calendar(&mut ws, 1, &plain)["page"].clone();
    let scene = id_of(&ws, "Scene 1");
    assert!(there_and_back(&mut ws, &scene).is_empty(), "a scene");
    assert!(there_and_back(&mut ws, &used).is_empty(), "the calendar");
    let view = ok(&mut ws, "calendar.get", Value::Null);
    assert_eq!((&view["page"], &view["others"]), (&used, &json!([])));
    let other = calendar(&mut ws, 500, &plain)["others"][0]["page"].clone();
    let tags = there_and_back(&mut ws, &other);
    assert_eq!(tags, ["conflict"], "another version stays one, tagged once");
}

#[test]
fn a_search_gives_as_many_pages_as_it_was_asked_for() {
    let mut ws = fresh();
    for title in ["Tide one", "Tide two", "Tide three"] {
        let note = create(&mut ws, "note", title, &Value::Null);
        write(&mut ws, &note, "The ferry waits.");
    }
    for (limit, found) in [(1, 1), (2, 2), (9, 3)] {
        for (name, query) in [("search.titles", "tide"), ("search.text", "ferry")] {
            let args = json!({"query": query, "kinds": [], "limit": limit});
            let hits = ok(&mut ws, name, args);
            assert_eq!(hits.as_array().map(Vec::len), Some(found), "{name}");
        }
    }
}

#[test]
fn a_name_in_a_comment_shows_that_comment_and_never_half_of_it_as_prose() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    for (body, before, after) in [
        ("Rain. %%ask Iris about it%% She left.", "ask ", " about it"),
        (
            "Rain. %%why?%% Iris left. %%ok?%% Night.",
            "Rain. ",
            " left. Night.",
        ),
    ] {
        write(&mut ws, &scene, body);
        let found = ok(&mut ws, "page.appearances", json!({"id": iris}));
        let excerpt = &found[0]["spots"][0]["excerpt"];
        let expected = json!({"before": before, "found": "Iris", "after": after});
        assert_eq!(excerpt, &expected, "{found}");
    }
}
