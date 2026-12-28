//! Facts by story date (ADR 0038): saved with the sheet, never lost by a merge, a restore,
//! a copy or a scene that goes.

use serde_json::{Value, json};
use wa_api::EditableMeta;
use wa_domain::{Page, PageId};

use super::{Ws, create, fresh, id_of, ok, pid, reopened, seen};

pub(super) fn text(value: &str) -> Value {
    json!({"type": "text", "value": value})
}

/// Mira, whose eyes are blue, then grey from day 14 as `scene` says.
pub(super) fn mira(ws: &mut Ws, scene: &Value) -> Value {
    let who = create(ws, "character", "Mira", &Value::Null);
    let change =
        json!({"from": {"day": 14, "time": "evening"}, "value": text("grey"), "scene": scene});
    save(ws, &who, |meta| {
        meta["fields"] = json!({"eyes": text("blue")});
        meta["field_changes"] = json!({"eyes": [change]});
    });
    who
}

pub(super) fn form(ws: &Ws, id: &Value) -> Value {
    json!(EditableMeta::of(&page(ws, id).meta))
}

pub(super) fn page(ws: &Ws, id: &Value) -> Page {
    let id: PageId = serde_json::from_value(id.clone()).unwrap();
    ws.state.pages[&id].clone()
}

/// Changes the details of a page as a writer who has seen it.
pub(super) fn save(ws: &mut Ws, id: &Value, change: impl FnOnce(&mut Value)) {
    let mut meta = form(ws, id);
    change(&mut meta);
    let args = seen(ws, json!({"id": id, "meta": meta}));
    ok(ws, "page.save_details", args);
}

pub(super) fn date(ws: &mut Ws, id: &Value, first: i64, last: i64) {
    save(ws, id, |meta| {
        meta["story_date"] = json!({"start": {"day": first}, "end": {"day": last}});
    });
}

#[test]
fn changes_are_kept_by_an_unlock_and_every_other_edit() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    let before = form(&ws, &who)["field_changes"].clone();
    save(&mut ws, &who, |meta| meta["synopsis"] = json!("A diver."));
    super::write(&mut ws, &who, "Text.");
    assert_eq!(form(&reopened(&ws), &who)["field_changes"], before);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["eyes"] = json!([]);
    });
    assert!(
        page(&ws, &who).meta.field_changes.is_empty(),
        "no empty list stays"
    );
}

/// Saves `mine` and then `theirs`, both made from the same form.
fn two_saves(mine: impl FnOnce(&mut Value), theirs: impl FnOnce(&mut Value)) -> (Ws, Value) {
    let mut ws = fresh();
    let who = mira(&mut ws, &Value::Null);
    let base = form(&ws, &who);
    let (mut first, mut second) = (base.clone(), base.clone());
    mine(&mut first);
    theirs(&mut second);
    for meta in [first, second] {
        ok(
            &mut ws,
            "page.save_details",
            json!({"id": who, "meta": meta, "base": base}),
        );
    }
    (ws, who)
}

fn copies(ws: &Ws) -> usize {
    let all = ws.state.pages.values();
    all.filter(|page| page.meta.title == "Mira (conflict copy)")
        .count()
}

#[test]
fn a_start_value_and_its_changes_merge_as_one_value() {
    let clear = |meta: &mut Value| meta["fields"] = json!({});
    let still = |meta: &mut Value| meta["field_changes"] = json!({});
    let (halves, _) = two_saves(clear, still);
    assert_eq!(
        copies(&halves),
        1,
        "one half cleared here, the other there: a copy is kept"
    );
    let later = |meta: &mut Value| {
        meta["fields"] = json!({});
        meta["field_changes"] = json!({"eyes": [{"from": {"day": 3}, "value": text("blue")}]});
    };
    let green = |meta: &mut Value| meta["fields"]["eyes"] = text("green");
    let (moved, _) = two_saves(green, later);
    assert_eq!(
        copies(&moved),
        1,
        "a value moved to a later date never hides another edit"
    );
    let other = |meta: &mut Value| meta["fields"]["want"] = text("The keys");
    let (ws, who) = two_saves(green, other);
    assert_eq!(copies(&ws), 0, "two different fields meet without a copy");
    assert_eq!(form(&ws, &who)["fields"]["eyes"], text("green"));
    assert_eq!(
        form(&ws, &who)["field_changes"]["eyes"][0]["value"],
        text("grey")
    );
}

#[test]
fn a_restore_puts_back_values_and_changes_together() {
    let mut ws = fresh();
    let who = mira(&mut ws, &Value::Null);
    let then = form(&ws, &who);
    let taken = ok(
        &mut ws,
        "snapshot.take",
        json!({"id": who, "label": "Then"}),
    );
    save(&mut ws, &who, |meta| {
        meta["fields"] = json!({});
        meta["field_changes"] = json!({"eyes": [{"from": {"day": 2}}]});
    });
    ok(&mut ws, "snapshot.restore", json!({"snapshot": taken}));
    assert_eq!(form(&ws, &who), then);
}

#[test]
fn a_page_named_only_in_a_change_has_a_backlink() {
    let mut ws = fresh();
    let vale = create(&mut ws, "place", "Port Vale", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["home"] =
            json!([{"from": {"day": 9}, "value": {"type": "link", "value": vale}}]);
    });
    for id in [&vale, &scene] {
        let links = ok(&mut ws, "page.get", json!({"id": id}))["backlinks"].clone();
        assert_eq!(links[0]["from"]["title"], "Mira");
    }
}

/// Merges the next scene, dated day 14 and named by a change, into Scene 1 dated `first..=last`.
fn merged_into(first: i64, last: i64) -> (Ws, Value) {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let one = id_of(&ws, "Scene 1");
    let two = create(&mut ws, "scene", "The accident", &chapter);
    date(&mut ws, &one, first, last);
    date(&mut ws, &two, 14, 14);
    let who = mira(&mut ws, &two);
    let args = json!({"id": one, "next": two});
    ok(&mut ws, "scene.merge", args);
    (ws, who)
}

#[test]
fn a_merged_scene_passes_on_only_a_day_it_covers() {
    let (ws, who) = merged_into(10, 20);
    let change = form(&ws, &who)["field_changes"]["eyes"][0].clone();
    assert_eq!(change["scene"], json!(pid(&ws, "Scene 1")));
    let (apart, sheet) = merged_into(10, 10);
    let dropped = form(&apart, &sheet)["field_changes"]["eyes"][0].clone();
    assert_eq!(dropped.get("scene"), None, "the other day is not its date");
    assert_eq!(
        dropped["from"],
        json!({"day": 14, "time": "evening"}),
        "the date stays"
    );
    assert_eq!(dropped["value"], text("grey"));
}

#[test]
fn a_comparison_says_when_only_a_later_value_differs() {
    let mut ws = fresh();
    let who = mira(&mut ws, &Value::Null);
    let taken = ok(
        &mut ws,
        "snapshot.take",
        json!({"id": who, "label": "Then"}),
    );
    let call = json!({"page": who, "snapshot": taken, "with": null});
    let same = ok(&mut ws, "snapshot.compare", call.clone());
    assert_eq!(same["details_differ"], false);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["eyes"][0]["value"] = text("green");
    });
    let differs = ok(&mut ws, "snapshot.compare", call);
    assert_eq!(differs["details_differ"], true);
}
