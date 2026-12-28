//! What a replacement leaves alone, and says so (ADR 0039).

use serde_json::{Value, json};
use wa_api::ApiError;

use super::replace::{find, page, replace, run, ticks, what};
use super::{call, create, fresh, id_of, ok, set_meta, write};

#[test]
fn a_page_that_is_not_as_it_was_listed_is_left_alone() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let ids: Vec<Value> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|title| {
            let id = create(&mut ws, "scene", title, &chapter);
            write(&mut ws, &id, "Iris% came.");
            id
        })
        .collect();
    let what = what("Iris", "Maeve");
    let pages = ticks(&find(&mut ws, &what));
    write(&mut ws, &ids[0], "Iris% came. Typed since.");
    set_meta(&mut ws, &ids[1], "Another title", &[], &json!({}));
    ok(&mut ws, "page.trash", json!({"id": ids[2]}));
    ok(
        &mut ws,
        "page.move",
        json!({"id": ids[3], "parent": null, "before": null}),
    );
    let held = [0, 1, 2].map(|at: usize| page(&ws, &ids[at]));
    let done = run(&mut ws, &what, &pages);
    let why: Vec<&Value> = done["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["why"])
        .collect();
    assert_eq!(why, ["changed", "changed", "gone"]);
    assert_eq!(done["pages"], 2, "one that only moved is changed");
    assert_eq!(held, [0, 1, 2].map(|at: usize| page(&ws, &ids[at])));
    assert_eq!(ws.state.snapshots.len(), 2, "none for a page left alone");
}

#[test]
fn a_result_that_would_hide_text_is_refused_and_copies_stay() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Iris% of the text.");
    let done = replace(&mut ws, &what("Iris", "50%"));
    assert_eq!(done["skipped"][0]["why"], "markup");
    assert_eq!(done["undo"], Value::Null);
    let stale = json!({"id": scene, "body": "Iris again.", "base": "never seen"});
    ok(&mut ws, "page.save_text", stale);
    let list = find(&mut ws, &what("Iris", "Maeve"));
    assert_eq!(list["copies"], 1, "said, not listed");
    assert_eq!(list["pages"].as_array().unwrap().len(), 1);
    for with in ["[a", "a|b", "%%", "a\nb"] {
        let refused = call(&mut ws, "replace.find", json!({"what": what("Iris", with)}));
        assert!(matches!(refused, Err(ApiError::Invalid(_))), "{with}");
    }
    let blank = call(&mut ws, "replace.find", json!({"what": what(" ", "x")}));
    assert!(
        matches!(blank, Err(ApiError::Invalid(_))),
        "nothing to find"
    );
}

#[test]
fn a_page_with_too_many_places_is_listed_in_part() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &"the ".repeat(5001));
    let list = find(&mut ws, &what("the", "a"));
    assert_eq!(list["more"], true);
    assert_eq!(list["pages"][0]["spots"].as_array().unwrap().len(), 5000);
}

#[test]
fn new_words_are_not_ticked_again_and_a_long_mark_is_told() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let long = format!("Iris {}", "x".repeat(3994));
    write(&mut ws, &scene, &long);
    super::marks::mark(&mut ws, &scene, &long, "fix");
    let what = what("Iris", "Iris Vane");
    assert_eq!(replace(&mut ws, &what)["marks_behind"], true);
    let list = find(&mut ws, &what);
    assert_eq!(list["pages"][0]["spots"][0]["doubt"], "already_new");
}
