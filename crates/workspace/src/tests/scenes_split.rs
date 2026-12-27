//! Splitting a scene: what goes to the new page, what stays, and what is refused (ADR 0033).

use serde_json::{Value, json};
use wa_api::{ApiError, SceneRefusal};
use wa_domain::{Page, PageId};

use super::marks::{mark, queue};
use super::{Ws, call, create, fresh, id_of, ok, pid, titles, write};

pub(super) const HEAD: &str = "The rain fell on the harbour. Nobody came.";
pub(super) const TAIL: &str = "The lamp went out. She waited.";

pub(super) fn whole() -> String {
    format!("{HEAD}\n\n{TAIL}")
}

/// The text of `page`, and where `text` starts in it.
fn cut_before(ws: &Ws, id: &Value, text: &str) -> (String, usize) {
    let body = page(ws, id).body.clone();
    let at = body.find(text).unwrap();
    (body, at)
}

/// Splits `page` right before `text`.
pub(super) fn split_at(ws: &mut Ws, page: &Value, text: &str) -> Result<Value, ApiError> {
    let (body, at) = cut_before(ws, page, text);
    call(
        ws,
        "scene.split",
        json!({"id": page, "at": at, "base": body}),
    )
}

pub(super) fn page<'a>(ws: &'a Ws, id: &Value) -> &'a Page {
    let id: PageId = serde_json::from_value(id.clone()).unwrap();
    &ws.state.pages[&id]
}

/// Titles of the pages under "Chapter 1", in order.
pub(super) fn chapter(ws: &mut Ws) -> Vec<String> {
    let tree = ok(ws, "binder.tree", Value::Null);
    titles(&tree[0]["children"][0]["children"], "page")
}

fn refusal(result: Result<Value, ApiError>) -> SceneRefusal {
    match result {
        Err(ApiError::Scene(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn the_text_after_the_cursor_becomes_the_next_scene() {
    let mut ws = fresh();
    let (scene, parent) = (id_of(&ws, "Scene 1"), id_of(&ws, "Chapter 1"));
    write(&mut ws, &scene, &whole());
    create(&mut ws, "scene", "Later", &parent);
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    assert_eq!(chapter(&mut ws), ["Scene 1", "Scene 1 (2)", "Later"]);
    assert_eq!(page(&ws, &scene).body, HEAD, "blank space at the cut goes");
    assert_eq!(page(&ws, &made["new"]).body, TAIL);
    let kept = ok(&mut ws, "snapshot.list", json!({"id": scene}));
    assert_eq!(kept[0]["label"], "Before splitting", "a way back for good");
    assert_eq!(ws.state.snapshots.values().next().unwrap().body, whole());
}

#[test]
fn the_new_scene_goes_on_with_the_details_but_not_the_synopsis_or_names() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    let id = pid(&ws, "Scene 1");
    let meta = json!({"title": "Arrival", "status": "revised", "synopsis": "She lands.",
        "tags": ["night"], "aliases": ["The landing"],
        "fields": {"pov": {"type": "text", "value": "Maren"}},
        "story_date": {"start": {"day": 12}}});
    let args = super::seen(&ws, json!({"id": scene, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    let (old, new) = (&ws.state.pages[&id].meta, &page(&ws, &made["new"]).meta);
    assert_eq!(new.title, "Arrival (2)");
    assert_eq!((new.status, &new.tags), (old.status, &old.tags));
    assert_eq!(
        (&new.fields, &new.story_date),
        (&old.fields, &old.story_date)
    );
    assert_eq!((new.synopsis.as_str(), new.aliases.len()), ("", 0));
    assert_eq!(
        (old.synopsis.as_str(), old.aliases.len()),
        ("She lands.", 1)
    );
}

#[test]
fn a_second_split_counts_on() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "One.\n\nTwo.\n\nThree.");
    split_at(&mut ws, &scene, "Three").unwrap();
    split_at(&mut ws, &scene, "Two").unwrap();
    let names = ["Scene 1", "Scene 1 (3)", "Scene 1 (2)"];
    assert_eq!(chapter(&mut ws), names, "no title twice");
    let second = id_of(&ws, "Scene 1 (3)");
    write(&mut ws, &second, "Two.\n\nHalf.");
    split_at(&mut ws, &second, "Half").unwrap();
    assert_eq!(chapter(&mut ws)[2], "Scene 1 (4)", "never “(3) (2)”");
}

#[test]
fn marks_follow_their_passage_and_one_across_the_cut_keeps_its_first_part() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    let stays = mark(&mut ws, &scene, "Nobody came.", "fix");
    let goes = mark(&mut ws, &scene, "The lamp went out.", "setup");
    let across = mark(&mut ws, &scene, "came.\n\nThe lamp", "cut");
    let writes = ws.store().writes;
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    assert_eq!(
        ws.store().writes - writes,
        5,
        "snapshot, two pages, two marks"
    );
    let on = |id: wa_domain::MarkId| match &ws.state.marks[&id] {
        wa_domain::MarkRecord::Live(mark) => (json!(mark.page), mark.anchor.quote.clone()),
        wa_domain::MarkRecord::Gone(_) => panic!("a live mark"),
    };
    assert_eq!(on(stays), (scene.clone(), "Nobody came.".to_owned()));
    assert_eq!(
        on(goes),
        (made["new"].clone(), "The lamp went out.".to_owned())
    );
    assert_eq!(
        on(across),
        (scene, "came.".to_owned()),
        "shorter, not detached"
    );
    let found = queue(&mut ws);
    assert!(found.iter().all(|row| !row["at"].is_null()), "{found:?}");
}

#[test]
fn a_repeated_passage_keeps_its_mark_on_the_right_side() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "No. One.\n\nNo. Two.\n\nNo. Three.");
    let args = json!({"page": scene, "from": 20, "to": 23, "kind": "fix", "note": ""});
    ok(&mut ws, "mark.add", args);
    let made = split_at(&mut ws, &scene, "No. Two").unwrap();
    let row = &queue(&mut ws)[0];
    assert_eq!((&row["page"], &row["at"]), (&made["new"], &json!(10)));
}

#[test]
fn what_cannot_be_split_changes_nothing() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let body = "\n Été %%note to self%% [[Maren]] end. ";
    write(&mut ws, &scene, body);
    let writes = ws.store().writes;
    let at = |text: &str| body.find(text).unwrap();
    let mut split = |place: usize, base: &str| {
        let args = json!({"id": scene, "at": place, "base": base});
        call(&mut ws, "scene.split", args)
    };
    for nothing in [0, at("Été"), body.len(), body.len() - 1] {
        let why = refusal(split(nothing, body));
        assert_eq!(why, SceneRefusal::NothingToSplit, "at {nothing}");
    }
    for inside in [at("%%note") + 1, at("self"), at("aren")] {
        let why = refusal(split(inside, body));
        assert_eq!(why, SceneRefusal::InsideMarkup, "at {inside}");
    }
    assert_eq!(refusal(split(at("end"), "Older.")), SceneRefusal::Changed);
    split(at("Été") + 1, body).expect_err("not on a character");
    split(9999, body).expect_err("past the end");
    let chapter = id_of(&ws, "Chapter 1");
    write(&mut ws, &chapter, "One.\n\nTwo.");
    let why = refusal(split_at(&mut ws, &chapter, "Two"));
    assert_eq!(why, SceneRefusal::HasPages);
    let note = create(&mut ws, "note", "A note", &Value::Null);
    write(&mut ws, &note, "One.\n\nTwo.");
    split_at(&mut ws, &note, "Two").expect_err("not in the manuscript");
    assert_eq!(
        ws.store().writes - writes,
        5,
        "this test's own page, two texts and their word counts"
    );
}
