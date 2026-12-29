//! Relationships: the right word on each page, exact limits, and what an edit keeps.

use serde_json::{Value, json};
use wa_domain::{Relation, RelationId};

use crate::tests::{NOW, Ws, at, call, call_at, create, fresh, ok};

fn draft(from: &Value, to: &Value, label: &str, back: &str) -> Value {
    json!({"from": from, "to": to, "label": label, "back": back, "note": "", "start": null,
        "end": null})
}

fn add(ws: &mut Ws, draft: &Value) -> RelationId {
    let args = json!({"id": null, "base": null, "draft": draft});
    serde_json::from_value(ok(ws, "relation.save", args)).unwrap()
}

fn people(ws: &mut Ws) -> [Value; 3] {
    ["Iris", "Maren", "Corvin"].map(|name| create(ws, "character", name, &Value::Null))
}

#[test]
fn each_page_shows_what_the_other_one_is_to_it() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    add(&mut ws, &draft(&iris, &maren, "mother of", "daughter of"));
    for (page, title, role) in [
        (&maren, "Iris", "mother of"),
        (&iris, "Maren", "daughter of"),
    ] {
        let rows = ok(&mut ws, "relation.list", json!({"page": page}));
        assert_eq!(rows.as_array().map(Vec::len), Some(1));
        assert_eq!(
            (&rows[0]["title"], &rows[0]["role"]),
            (&json!(title), &json!(role))
        );
    }
}

#[test]
fn a_label_holds_100_characters_and_a_note_10_000_and_not_one_more() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    for (field, most) in [("label", 100), ("back", 100), ("note", 10_000)] {
        let mut sent = draft(&iris, &maren, "a", "b");
        sent[field] = json!("é".repeat(most));
        let id = add(&mut ws, &sent);
        let kept = json!(ws.store().relations[&id]);
        assert_eq!(kept[field], sent[field], "{field} kept whole");
        let held = ws.store().relations.len();
        sent[field] = json!("é".repeat(most + 1));
        let args = json!({"id": null, "base": null, "draft": sent});
        assert!(call(&mut ws, "relation.save", args).is_err(), "{field}");
        assert_eq!(ws.store().relations.len(), held, "nothing stored");
    }
}

#[test]
fn an_edit_changes_everything_the_writer_changed_and_keeps_when_it_was_made() {
    let mut ws = fresh();
    let [iris, maren, corvin] = people(&mut ws);
    let base = draft(&iris, &maren, "sister of", "sister of");
    let id = add(&mut ws, &base);
    let mut changed = draft(&corvin, &iris, "teacher of", "pupil of");
    changed["note"] = json!("At the harbour.");
    (changed["start"], changed["end"]) = (json!(3), json!(9));
    let args = json!({"id": id, "base": base, "draft": changed});
    let saved = call_at(&mut ws, "relation.save", args, at(5)).unwrap();
    assert_eq!(saved, json!(id), "the same relationship");
    let expected = Relation {
        id,
        from: serde_json::from_value(corvin).unwrap(),
        to: serde_json::from_value(iris).unwrap(),
        label: "teacher of".to_owned(),
        back: "pupil of".to_owned(),
        note: "At the harbour.".to_owned(),
        start: Some(3),
        end: Some(9),
        conflict: false,
        created: NOW,
        updated: at(5),
        extra: wa_domain::Extra::new(),
    };
    assert_eq!(ws.store().relations[&id], expected);
    let left = ok(&mut ws, "relation.list", json!({"page": maren}));
    assert_eq!(left, json!([]), "no longer about Maren");
}

#[test]
fn the_overview_lists_characters_first_then_other_pages_by_title() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    let abbey = create(&mut ws, "place", "Abbey", &Value::Null);
    add(&mut ws, &draft(&maren, &abbey, "keeper of", "kept by"));
    add(&mut ws, &draft(&abbey, &iris, "home of", "lives at"));
    let groups = ok(&mut ws, "relation.all", Value::Null);
    let shown: Vec<(&str, usize)> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|it| {
            (
                it["title"].as_str().unwrap(),
                it["rows"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [("Iris", 1), ("Maren", 1), ("Abbey", 2)],
        "Corvin has none"
    );
}

#[test]
fn a_version_that_lost_is_kept_as_made_now() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    let id = add(&mut ws, &draft(&iris, &maren, "sister of", "sister of"));
    let version = ws.relations().get(id).unwrap().clone();
    let copy = RelationId::from_bytes([3; 16]);
    ws.relations()
        .add_copy(copy, version.clone(), at(5))
        .unwrap();
    let kept = &ws.store().relations[&copy];
    assert_eq!((kept.created, kept.updated), (at(5), at(5)));
    assert!(kept.says_same(&version), "says what the lost one said");
    assert_eq!(ws.store().relations[&id], version, "the other is as it was");
}

#[test]
fn a_relationship_that_can_no_longer_be_read_leaves_the_pages_and_its_file_is_not_touched() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    let id = add(&mut ws, &draft(&iris, &maren, "sister of", "sister of"));
    let writes = ws.store().writes;
    ws.relations().forget(id);
    let rows = ok(&mut ws, "relation.list", json!({"page": iris}));
    assert_eq!(rows, json!([]));
    assert_eq!(ws.store().writes, writes, "nothing is written over it");
}

#[test]
fn a_removed_relationship_that_came_back_is_removed_again_for_every_device() {
    let mut ws = fresh();
    let [iris, maren, _] = people(&mut ws);
    let id = add(&mut ws, &draft(&iris, &maren, "sister of", "sister of"));
    ws.relations().bury(id, at(5)).unwrap();
    let rows = ok(&mut ws, "relation.list", json!({"page": iris}));
    assert_eq!(rows, json!([]));
    let marker = &ws.store().relation_tombstones[&id];
    assert_eq!((marker.id, marker.deleted), (id, at(5)), "for the others");
}

#[test]
fn debug_output_counts_relationships_and_never_shows_their_words() {
    let mut ws = fresh();
    let [iris, maren, corvin] = people(&mut ws);
    for other in [&maren, &corvin] {
        add(&mut ws, &draft(&iris, other, "secret of", "secret of"));
    }
    assert_eq!(format!("{:?}", ws.relations()), "Relations { count: 2 }");
}
