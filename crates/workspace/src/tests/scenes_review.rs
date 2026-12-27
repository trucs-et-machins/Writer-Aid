//! What the review of split and merge found (ADR 0033).

use serde_json::{Value, json};
use wa_api::{ApiError, SceneRefusal};

use super::marks::{mark, queue};
use super::scenes_merge::{merge, two};
use super::scenes_split::{TAIL, page, split_at, whole};
use super::{Ws, call, create, fresh, id_of, ok, reopened, seen, set_meta, write};

fn undo(ws: &mut Ws, made: &Value) -> Result<Value, ApiError> {
    call(ws, "scene.undo", json!({"undo": made["undo"]}))
}

const CHANGED: ApiError = ApiError::Scene(SceneRefusal::Changed);

fn split_whole(ws: &mut Ws) -> (Value, Value) {
    let scene = id_of(ws, "Scene 1");
    write(ws, &scene, &whole());
    let made = split_at(ws, &scene, TAIL).unwrap();
    (scene, made)
}

#[test]
fn an_undo_from_before_a_lock_never_hits_a_later_split() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "One.\n\nTwo.\n\nThree.");
    let old = split_at(&mut ws, &scene, "Three").unwrap();
    let mut ws = reopened(&ws);
    split_at(&mut ws, &scene, "Two").unwrap();
    let gone = ApiError::Scene(SceneRefusal::UndoGone);
    assert_eq!(undo(&mut ws, &old), Err(gone));
}

#[test]
fn a_mark_added_since_stops_the_undo() {
    let mut ws = fresh();
    let (_, made) = split_whole(&mut ws);
    mark(&mut ws, &made["new"], "She waited.", "fix");
    assert_eq!(undo(&mut ws, &made), Err(CHANGED), "a mark");
}

#[test]
fn a_relationship_added_since_stops_the_undo() {
    let mut ws = fresh();
    let (_, made) = split_whole(&mut ws);
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    let draft = json!({"from": maren, "to": made["new"], "label": "in", "back": "has",
        "note": "", "start": null, "end": null});
    let args = json!({"id": null, "base": null, "draft": draft});
    ok(&mut ws, "relation.save", args);
    assert_eq!(undo(&mut ws, &made), Err(CHANGED), "a relationship");
}

#[test]
fn a_link_added_since_stops_the_undo() {
    let mut ws = fresh();
    let (_, made) = split_whole(&mut ws);
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[Scene 1 (2)]].");
    assert_eq!(undo(&mut ws, &made), Err(CHANGED), "a link");
}

#[test]
fn a_mark_added_since_a_merge_stops_the_undo() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let made = merge(&mut ws, &first, &second).unwrap();
    mark(&mut ws, &first, "She waited.", "fix");
    assert_eq!(undo(&mut ws, &made), Err(CHANGED), "a mark after a merge");
}

#[test]
fn typing_on_a_scene_that_was_merged_away_brings_it_back() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    merge(&mut ws, &first, &second).unwrap();
    let args = json!({"id": second, "base": TAIL, "body": TAIL});
    ok(&mut ws, "page.save_text", args);
    assert!(page(&ws, &second).meta.trashed.is_some(), "nothing typed");
    let typed = format!("{TAIL} NEW WORDS");
    let more = json!({"id": second, "base": TAIL, "body": typed});
    ok(&mut ws, "page.save_text", more);
    let page = page(&ws, &second);
    assert_eq!(
        (page.meta.trashed, page.body.as_str()),
        (None, typed.as_str())
    );
}

#[test]
fn the_pages_own_version_is_the_newest_in_its_history() {
    for _ in 0..8 {
        let mut ws = fresh();
        let (first, second) = two(&mut ws);
        merge(&mut ws, &first, &second).unwrap();
        let kept = ok(&mut ws, "snapshot.list", json!({"id": first}));
        assert_eq!(kept[0]["label"], "Before merging “The crossing”");
    }
}

#[test]
fn a_mark_on_blank_space_at_the_join_stays_beside_it() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    write(&mut ws, &first, "Nobody came.\n\n\n\n\n\n");
    write(&mut ws, &second, "É");
    mark(&mut ws, &first, "came.\n\n\n\n\n\n", "fix");
    mark(&mut ws, &first, "\n\n\n\n\n", "cut");
    merge(&mut ws, &first, &second).unwrap();
    let mut quotes: Vec<Value> = queue(&mut ws)
        .iter()
        .map(|it| it["quote"].clone())
        .collect();
    quotes.sort_by_key(ToString::to_string);
    assert_eq!(quotes, [".", "came."]);
    assert!(queue(&mut ws).iter().all(|it| !it["at"].is_null()));
}

#[test]
fn a_mark_on_blank_space_at_the_cut_stays_before_it() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "One.\n\nTwo.\n\nThree.");
    let args = json!({"page": scene, "from": 4, "to": 6, "kind": "check", "note": ""});
    ok(&mut ws, "mark.add", args);
    split_at(&mut ws, &scene, "Two").unwrap();
    let row = &queue(&mut ws)[0];
    assert_eq!(
        (&row["page"], &row["quote"]),
        (&scene, &json!(".")),
        "before the cut"
    );
}

#[test]
fn labels_stay_byte_for_byte_and_trashed_pages_keep_their_links() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let (from, to) = (
        second.as_str().unwrap().to_owned(),
        first.as_str().unwrap().to_owned(),
    );
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(
        &mut ws,
        &note,
        &format!("[[@{from}|yes|no]] [[The crossing| a\tb ]]"),
    );
    ok(&mut ws, "page.trash", json!({"id": note}));
    merge(&mut ws, &first, &second).unwrap();
    ok(&mut ws, "page.restore", json!({"id": note}));
    let expected = format!("[[@{to}|yes|no]] [[@{to}| a\tb ]]");
    assert_eq!(page(&ws, &note).body, expected);
}

#[test]
fn a_conflict_copy_is_settled_before_it_is_split() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    let meta = json!({"title": "Scene 1", "status": null, "synopsis": "", "tags": ["conflict"],
        "aliases": [], "fields": {}});
    let args = seen(&ws, json!({"id": scene, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    let refused = ApiError::Scene(SceneRefusal::ConflictCopy);
    assert_eq!(split_at(&mut ws, &scene, TAIL), Err(refused));
}

#[test]
fn a_year_in_a_title_is_no_counter_and_no_scene_links_to_itself() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &whole());
    set_meta(&mut ws, &scene, "London (1944)", &[], &json!({}));
    let made = split_at(&mut ws, &scene, TAIL).unwrap();
    assert_eq!(page(&ws, &made["new"]).meta.title, "London (1944) (2)");
    let fields = json!({"after": {"type": "link", "value": scene},
        "near": {"type": "links", "value": [scene]}});
    set_meta(&mut ws, &made["new"], "Later", &[], &fields);
    merge(&mut ws, &scene, &made["new"]).unwrap();
    let kept = json!(page(&ws, &scene).meta.fields);
    assert_eq!(kept, json!({"near": {"type": "links", "value": []}}));
}
