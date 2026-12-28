//! Facts that change where there is no scene: backlinks, the trash and the peek card show
//! the whole history, never the first value alone (ADR 0038).

use serde_json::{Value, json};

use super::facts::{mira, save, text};
use super::{Ws, create, fresh, id_of, ok};

fn context(ws: &mut Ws, id: &Value) -> Value {
    ok(ws, "page.get", json!({"id": id}))["backlinks"][0]["context"].clone()
}

fn link(id: &Value) -> Value {
    json!({"type": "link", "value": id})
}

#[test]
fn a_backlink_says_the_date_of_a_change_or_that_its_scene_changes_it() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let who = mira(&mut ws, &scene);
    let vale = create(&mut ws, "place", "Port Vale", &Value::Null);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["home"] = json!([
            {"from": {"day": 30}, "value": link(&vale)}, {"from": {"day": 9}, "value": link(&vale)}]);
    });
    assert_eq!(
        context(&mut ws, &vale),
        "Home, from Day 10",
        "the first one"
    );
    assert_eq!(context(&mut ws, &scene), "eyes, changes here");
    save(&mut ws, &who, |meta| meta["fields"]["home"] = link(&vale));
    assert_eq!(
        context(&mut ws, &vale),
        "Home",
        "the first value, as before"
    );
}

/// The sheet fields of `id` as the trash shows them.
fn read(ws: &mut Ws, id: &Value, snapshot: &Value) -> Value {
    let args = json!({"id": id, "snapshot": snapshot});
    ok(ws, "trash.read", args)["text"]["fields"].clone()
}

#[test]
fn the_trash_shows_the_whole_history_of_a_field_and_of_a_snapshot() {
    let mut ws = fresh();
    let who = mira(&mut ws, &Value::Null);
    let label = json!({"id": who, "label": "Then"});
    let snapshot = ok(&mut ws, "snapshot.take", label);
    save(&mut ws, &who, |meta| {
        meta["fields"]["want"] = text("Keys");
        meta["field_changes"]["home"] = json!([{"from": {"day": 3}},
            {"from": {"day": 1}, "value": link(&json!("0123456789abcdefghjkmnpqrs"))}]);
    });
    ok(&mut ws, "page.trash", json!({"id": who}));
    let eyes = json!(["eyes", "blue → grey (from Day 15 · evening)"]);
    let home = "nothing known → (missing page) (from Day 2) → nothing known (from Day 4)";
    let now = json!([["Home", home], ["Want", "Keys"], eyes]);
    assert_eq!(read(&mut ws, &who, &Value::Null), now);
    assert_eq!(read(&mut ws, &who, &snapshot), json!([eyes]));
}

#[test]
fn an_ordinary_field_in_the_trash_names_a_trashed_page_as_before() {
    let mut ws = fresh();
    let vale = create(&mut ws, "place", "Port Vale", &Value::Null);
    let who = create(&mut ws, "character", "Mira", &Value::Null);
    save(&mut ws, &who, |meta| {
        meta["fields"] = json!({"home": link(&vale)});
    });
    for id in [&vale, &who] {
        ok(&mut ws, "page.trash", json!({"id": id}));
    }
    assert_eq!(
        read(&mut ws, &who, &Value::Null),
        json!([["Home", "Port Vale"]])
    );
}

#[test]
fn a_card_and_the_trash_list_show_the_path_of_a_changing_summary() {
    let mut ws = fresh();
    let who = create(&mut ws, "character", "Mira", &Value::Null);
    save(&mut ws, &who, |meta| {
        meta["field_changes"] =
            json!({"description": [{"from": {"day": 5}, "value": text("A captain.")}]});
    });
    let peek = |held: &mut Ws| ok(held, "page.peek", json!({"id": who}))["summary"].clone();
    assert_eq!(peek(&mut ws), "nothing known → A captain. (from Day 6)");
    save(&mut ws, &who, |meta| {
        meta["fields"] = json!({"description": text("A diver.")});
    });
    let path = "A diver. → A captain. (from Day 6)";
    assert_eq!(peek(&mut ws), path);
    super::write(&mut ws, &who, "");
    ok(&mut ws, "page.trash", json!({"id": who}));
    let list = ok(&mut ws, "trash.list", Value::Null);
    assert_eq!(list[0]["excerpt"], path);
    save(&mut ws, &who, |meta| {
        meta["fields"] = json!({"description": text(&"deep water ".repeat(40))});
    });
    let long = peek(&mut ws).as_str().unwrap().to_owned();
    assert!(long.ends_with('…') && long.chars().count() <= 221, "{long}");
}
