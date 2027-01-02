//! `echo.list` and `echo.show`: which pages count, how places are named, what is left out.

use serde_json::{Value, json};

use super::{Ws, create, fresh, id_of, ok, set_meta, write};

/// A scene of "Chapter 1".
fn scene(ws: &mut Ws, title: &str, body: &str) -> Value {
    let chapter = id_of(ws, "Chapter 1");
    let id = create(ws, "scene", title, &chapter);
    write(ws, &id, body);
    id
}

fn list(ws: &mut Ws) -> Value {
    ok(ws, "echo.list", json!(null))
}

/// The echo whose phrase holds `words`.
fn echo_of(list: &Value, words: &str) -> Option<Value> {
    let echoes = list["echoes"].as_array().unwrap().iter();
    let mut found = echoes.filter(|it| it["phrase"].as_str().unwrap().contains(words));
    found.next().cloned()
}

fn show(ws: &mut Ws, echo: &Value) -> Vec<Value> {
    let args = json!({"key": echo["key"], "spots": echo["spots"]});
    ok(ws, "echo.show", args).as_array().unwrap().clone()
}

fn titles(places: &[Value]) -> Vec<&str> {
    places
        .iter()
        .map(|it| it["page"]["title"].as_str().unwrap())
        .collect()
}

const BREATH: &str = "Mira let out a long breath.";

#[test]
fn a_phrase_is_counted_by_chapter_in_binder_order() {
    let mut ws = fresh();
    scene(&mut ws, "One", BREATH);
    scene(&mut ws, "Two", "Then Tom let out a long breath and sat.");
    let book = id_of(&ws, "My Book");
    let loose = create(&mut ws, "scene", "Apart", &book);
    write(&mut ws, &loose, "Nobody let out a long breath there.");
    let found = list(&mut ws);
    assert_eq!(found["more"], false);
    let echo = echo_of(&found, "long breath").unwrap();
    assert_eq!(echo["spots"].as_array().unwrap().len(), 3);
    assert_eq!(
        echo["chapters"],
        json!([
            {"number": 1, "title": "Chapter 1", "count": 2},
            {"number": null, "title": "Apart", "count": 1},
        ])
    );
    let places = show(&mut ws, &echo);
    assert_eq!(titles(&places), ["One", "Two", "Apart"]);
    assert_eq!(places[0]["under"], "Chapter 1");
    assert_eq!(places[2]["under"], "My Book");
    let excerpt = &places[1]["excerpt"];
    assert!(excerpt["found"].as_str().unwrap().contains("long breath"));
    assert!(excerpt["before"].as_str().unwrap().starts_with("Then Tom"));
    assert_eq!(places[1]["at"], echo["spots"][1]["at"]);
}

#[test]
fn the_trash_conflict_copies_and_notes_are_not_counted() {
    let mut ws = fresh();
    scene(&mut ws, "One", BREATH);
    let gone = scene(&mut ws, "Gone", BREATH);
    ok(&mut ws, "page.trash", json!({"id": gone}));
    let copy = scene(&mut ws, "Copy", BREATH);
    let meta = json!({"title": "Copy", "status": null, "synopsis": "", "tags": ["conflict"],
        "aliases": [], "fields": {}});
    let args = super::seen(&ws, json!({"id": copy, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    let note = create(&mut ws, "note", "Note", &Value::Null);
    write(&mut ws, &note, BREATH);
    assert_eq!(echo_of(&list(&mut ws), "long breath"), None, "one place");
    scene(&mut ws, "Two", BREATH);
    let echo = echo_of(&list(&mut ws), "long breath").unwrap();
    assert_eq!(titles(&show(&mut ws, &echo)), ["One", "Two"]);
}

#[test]
fn names_of_the_wiki_are_no_echo() {
    let mut ws = fresh();
    scene(&mut ws, "One", "Old Tom of the Ferry came.");
    scene(&mut ws, "Two", "Old Tom of the Ferry left.");
    assert!(echo_of(&list(&mut ws), "Tom of the Ferry").is_some());
    let tom = create(&mut ws, "character", "Tom", &Value::Null);
    set_meta(&mut ws, &tom, "Old Tom of the Ferry", &[], &json!({}));
    assert_eq!(echo_of(&list(&mut ws), "Tom of the Ferry"), None);
}

#[test]
fn a_place_that_changed_or_went_to_the_trash_is_left_out() {
    let mut ws = fresh();
    let one = scene(&mut ws, "One", BREATH);
    let two = scene(&mut ws, "Two", BREATH);
    scene(&mut ws, "Three", BREATH);
    let echo = echo_of(&list(&mut ws), "long breath").unwrap();
    write(&mut ws, &one, "Rewritten from the start, all of it.");
    ok(&mut ws, "page.trash", json!({"id": two}));
    assert_eq!(titles(&show(&mut ws, &echo)), ["Three"]);
    let mut wrong = echo.clone();
    wrong["spots"][2]["len"] = json!(100_000);
    assert_eq!(show(&mut ws, &wrong), Vec::<Value>::new());
}

#[test]
fn comments_stay_out_of_excerpts_and_links_show_their_text() {
    let mut ws = fresh();
    let body = "%%secret%% At last [[Mira|she]] let out a long breath %%hush%% by the door.";
    scene(&mut ws, "One", body);
    scene(&mut ws, "Two", "Again [[Mira|she]] let out a long breath.");
    let echo = echo_of(&list(&mut ws), "long breath").unwrap();
    for place in show(&mut ws, &echo) {
        let excerpt = &place["excerpt"];
        let line = ["before", "found", "after"]
            .map(|part| excerpt[part].as_str().unwrap())
            .concat();
        for mark in ["%%", "secret", "hush", "[[", "]]", "|"] {
            assert!(!line.contains(mark), "{mark} in {line}");
        }
        assert!(line.contains("she let out a long breath"), "{line}");
    }
}
