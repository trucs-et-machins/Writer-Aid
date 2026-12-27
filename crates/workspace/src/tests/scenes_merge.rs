//! Merging a scene with the next one: text, details, and what pointed at it (ADR 0033).

use serde_json::{Value, json};
use wa_api::{ApiError, SceneRefusal};
use wa_domain::{Pin, PinId, Rank};

use super::marks::{mark, queue};
use super::scenes_split::{HEAD, TAIL, chapter, page, whole};
use super::{NOW, Ws, call, create, fresh, id_of, ok, pid, seen, write};

/// "Scene 1" holding [`HEAD`], then "The crossing" holding [`TAIL`].
pub(super) fn two(ws: &mut Ws) -> (Value, Value) {
    let (first, parent) = (id_of(ws, "Scene 1"), id_of(ws, "Chapter 1"));
    write(ws, &first, HEAD);
    let second = create(ws, "scene", "The crossing", &parent);
    write(ws, &second, TAIL);
    (first, second)
}

pub(super) fn merge(ws: &mut Ws, first: &Value, second: &Value) -> Result<Value, ApiError> {
    call(ws, "scene.merge", json!({"id": first, "next": second}))
}

fn refusal(result: Result<Value, ApiError>) -> SceneRefusal {
    match result {
        Err(ApiError::Scene(why)) => why,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn details(ws: &mut Ws, id: &Value, meta: &Value) {
    let args = seen(ws, json!({"id": id, "meta": meta}));
    ok(ws, "page.save_details", args);
}

#[test]
fn the_next_text_is_added_and_both_versions_stay_in_the_history() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let merged = merge(&mut ws, &first, &second).unwrap();
    assert_eq!(page(&ws, &first).body, whole());
    assert_eq!(merged["at"], HEAD.len() + 2, "where the added text starts");
    assert_eq!(merged["differing"], false);
    assert_eq!(chapter(&mut ws), ["Scene 1"]);
    let gone = page(&ws, &second);
    assert_eq!((gone.body.as_str(), gone.meta.trashed), (TAIL, Some(NOW)));
    let kept = ok(&mut ws, "snapshot.list", json!({"id": first}));
    let mut labels: Vec<&str> = kept
        .as_array()
        .unwrap()
        .iter()
        .map(|it| it["label"].as_str().unwrap())
        .collect();
    labels.sort_unstable();
    assert_eq!(
        labels,
        [
            "Before merging “The crossing”",
            "“The crossing”, before it was merged in"
        ]
    );
}

#[test]
fn details_are_joined_and_the_first_scene_wins_where_only_one_fits() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let text = |value: &str| json!({"type": "text", "value": value});
    details(
        &mut ws,
        &first,
        &json!({"title": "Scene 1", "status": "final", "synopsis": "She lands.",
        "tags": ["night"], "aliases": [], "fields": {"pov": text("Maren"), "mood": text("")}}),
    );
    details(
        &mut ws,
        &second,
        &json!({"title": "The crossing", "status": "draft",
        "synopsis": "The lamp fails.", "tags": ["night", "sea"], "aliases": ["The ferry"],
        "fields": {"pov": text("Iris"), "mood": text("grim")},
        "story_date": {"start": {"day": 3}}}),
    );
    let merged = merge(&mut ws, &first, &second).unwrap();
    let meta = json!(page(&ws, &first).meta);
    assert_eq!(merged["differing"], true, "two points of view");
    assert_eq!(meta["title"], "Scene 1");
    assert_eq!(meta["status"], "draft", "as far as its least finished part");
    assert_eq!(meta["synopsis"], "She lands.\nThe lamp fails.");
    assert_eq!(meta["tags"], json!(["night", "sea"]));
    assert_eq!(meta["aliases"], json!(["The ferry"]));
    assert_eq!(meta["fields"]["pov"], text("Maren"));
    assert_eq!(meta["fields"]["mood"], text("grim"), "a blank gives way");
    assert_eq!(meta["story_date"]["start"]["day"], 3);
}

#[test]
fn links_lead_to_the_scene_that_stays_and_read_as_before() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let id = second.as_str().unwrap().to_owned();
    let to = first.as_str().unwrap().to_owned();
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    let body = format!("See [[@{id}]], [[the crossing]], [[@{id}|there]] and [[Maren]].");
    write(&mut ws, &note, &body);
    let on_link = mark(&mut ws, &note, &format!("[[@{id}|there]] and"), "check");
    let copy = create(&mut ws, "note", "Plan (conflict copy)", &Value::Null);
    write(&mut ws, &copy, &body);
    details(
        &mut ws,
        &copy,
        &json!({"title": "Plan (conflict copy)", "status": null,
        "synopsis": "", "tags": ["conflict"], "aliases": [], "fields": {}}),
    );
    merge(&mut ws, &first, &second).unwrap();
    assert_eq!(
        page(&ws, &note).body,
        format!(
            "See [[@{to}|The crossing]], [[@{to}|the crossing]], [[@{to}|there]] and [[Maren]]."
        )
    );
    assert_eq!(
        page(&ws, &copy).body,
        body,
        "a copy stays the version it keeps"
    );
    let row = queue(&mut ws)
        .into_iter()
        .find(|row| row["id"] == json!(on_link))
        .unwrap();
    assert!(!row["at"].is_null(), "the mark on a changed link holds");
}

#[test]
fn a_title_another_page_answers_to_is_left_alone() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    create(&mut ws, "place", "The Crossing", &Value::Null);
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[The crossing]].");
    merge(&mut ws, &first, &second).unwrap();
    assert_eq!(page(&ws, &note).body, "See [[The crossing]].");
}

#[test]
fn marks_setups_pins_and_relationships_come_along() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    let setup = mark(&mut ws, &second, "The lamp went out.", "setup");
    let args =
        json!({"page": first, "from": 0, "to": 8, "kind": "payoff", "note": "", "pays_off": setup});
    ok(&mut ws, "mark.add", args);
    let lost = mark(&mut ws, &second, "She waited.", "fix");
    write(&mut ws, &second, "The lamp went out.");
    let draft = json!({"from": maren, "to": second, "label": "leads", "back": "led by",
        "note": "", "start": null, "end": null});
    ok(
        &mut ws,
        "relation.save",
        json!({"id": null, "base": null, "draft": draft}),
    );
    let pin = PinId::from_bytes([5; 16]);
    ws.state.pins.insert(Pin {
        id: pin,
        map: pid(&ws, "Maren"),
        page: pid(&ws, "The crossing"),
        x: 1,
        y: 2,
        label: "here".to_owned(),
        conflict: false,
        of: None,
        created: NOW,
        updated: NOW,
        extra: wa_domain::Extra::new(),
    });
    merge(&mut ws, &first, &second).unwrap();
    let ledger = ok(&mut ws, "ledger.list", Value::Null);
    assert_eq!(ledger["paid"].as_array().unwrap().len(), 1, "{ledger}");
    let row = queue(&mut ws)
        .into_iter()
        .find(|row| row["id"] == json!(lost))
        .unwrap();
    assert_eq!(
        (&row["page"], &row["at"]),
        (&first, &Value::Null),
        "still listed as detached"
    );
    let related = ok(&mut ws, "relation.list", json!({"page": first}));
    assert_eq!(related[0]["title"], "Maren");
    assert_eq!(json!(ws.state.pins.get(pin).unwrap().page), first);
}

#[test]
fn a_comment_left_open_does_not_swallow_the_second_text() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    write(&mut ws, &first, "Rain. %%check the tide");
    merge(&mut ws, &first, &second).unwrap();
    let body = &page(&ws, &first).body;
    assert_eq!(*body, format!("Rain. %%check the tide%%\n\n{TAIL}"));
    write(&mut ws, &first, " \n");
}

#[test]
fn what_cannot_be_merged_changes_nothing() {
    let mut ws = fresh();
    let (first, second) = two(&mut ws);
    let parent = id_of(&ws, "Chapter 1");
    let third = create(&mut ws, "scene", "Third", &parent);
    let odd = create(&mut ws, "chapter", "Odd", &parent);
    let under = create(&mut ws, "note", "Under", &third);
    let before = ws.store().writes;
    assert_eq!(
        refusal(merge(&mut ws, &first, &third)),
        SceneRefusal::HasPages
    );
    assert_eq!(
        refusal(merge(&mut ws, &second, &first)),
        SceneRefusal::NotNext
    );
    assert_eq!(
        refusal(merge(&mut ws, &first, &first)),
        SceneRefusal::NotNext
    );
    assert_eq!(ws.store().writes, before, "nothing written");
    ok(&mut ws, "page.trash", json!({"id": under}));
    assert_eq!(
        refusal(merge(&mut ws, &third, &odd)),
        SceneRefusal::DifferentKind
    );
    ws.state
        .pages
        .get_mut(&pid(&ws, "The crossing"))
        .unwrap()
        .meta
        .tags = vec!["conflict".to_owned()];
    assert_eq!(
        refusal(merge(&mut ws, &first, &second)),
        SceneRefusal::ConflictCopy
    );
    assert!(page(&ws, &first).meta.rank < Rank::between(Some(&page(&ws, &odd).meta.rank), None));
}
