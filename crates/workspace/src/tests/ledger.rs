//! The setup/payoff ledger (ADR 0025): setups need a label, payoffs a live setup; the
//! ledger pairs them, lists open setups and orphans, and continuity flags late open setups.

use serde_json::{Value, json};
use wa_api::ApiError;

use super::continuity::{of, pair};
use super::marks::queue;
use super::{Ws, call, create, fresh, id_of, ok, write};

const TEXT: &str = "The gun hung over the fire. Nobody touched it. Then it went off.";

/// "Scene 1" in Chapter 1, then "Chapter 2" holding "Scene 2" to "Scene 4", each with TEXT.
fn book(ws: &mut Ws) -> [Value; 4] {
    let first = id_of(ws, "Scene 1");
    write(ws, &first, TEXT);
    let two = create(ws, "chapter", "Chapter 2", &id_of(ws, "My Book"));
    let scenes = ["Scene 2", "Scene 3", "Scene 4"].map(|title| {
        let id = create(ws, "scene", title, &two);
        write(ws, &id, TEXT);
        id
    });
    let [a, b, c] = scenes;
    [first, a, b, c]
}

/// Adds a mark on `quote` of `page`.
fn add(
    ws: &mut Ws,
    page: &Value,
    quote: &str,
    (kind, note): (&str, &str),
    pays_off: Option<&Value>,
) -> Result<Value, ApiError> {
    let from = TEXT.find(quote).unwrap();
    let args = json!({"page": page, "from": from, "to": from + quote.len(), "kind": kind,
        "note": note, "pays_off": pays_off});
    call(ws, "mark.add", args)
}

fn ledger(ws: &mut Ws) -> Value {
    ok(ws, "ledger.list", Value::Null)
}

#[test]
fn a_setup_needs_a_label_and_a_payoff_a_live_setup() {
    let mut ws = fresh();
    let [scene, ..] = book(&mut ws);
    let blank = add(&mut ws, &scene, "The gun", ("setup", "  "), None);
    assert!(matches!(blank, Err(ApiError::Invalid(_))), "{blank:?}");
    let alone = add(&mut ws, &scene, "went off", ("payoff", ""), None);
    assert!(matches!(alone, Err(ApiError::Invalid(_))), "{alone:?}");
    let fix = add(&mut ws, &scene, "Nobody", ("fix", ""), None).unwrap();
    let on_fix = add(&mut ws, &scene, "went off", ("payoff", ""), Some(&fix));
    assert!(
        matches!(on_fix, Err(ApiError::Invalid(_))),
        "a reading mark is no setup"
    );
    let to_setup = call(
        &mut ws,
        "mark.edit",
        json!({"id": fix, "kind": "setup", "note": "Gun"}),
    );
    assert!(
        matches!(to_setup, Err(ApiError::Invalid(_))),
        "kinds stay apart"
    );
}

/// A setup on Scene 1 paid off on Scene 4, and an open one: (Scene 4, setup, payoff).
fn gun_and_shot(ws: &mut Ws) -> (Value, Value, Value) {
    let [first, _, _, last] = book(ws);
    let gun = add(ws, &first, "The gun", ("setup", " The gun "), None).unwrap();
    add(ws, &first, "Nobody", ("setup", "Who touches it?"), None).unwrap();
    let shot = add(ws, &last, "went off", ("payoff", ""), Some(&gun)).unwrap();
    (last, gun, shot)
}

#[test]
fn the_ledger_pairs_setups_and_payoffs_by_chapter() {
    let mut ws = fresh();
    let (last, gun, shot) = gun_and_shot(&mut ws);
    let found = ledger(&mut ws);
    let paid = &found["paid"][0];
    assert_eq!(
        (&paid["setup"]["note"], &paid["setup"]["chapter"]),
        (&json!("The gun"), &json!(1))
    );
    assert_eq!(
        (&paid["payoffs"][0]["mark"], &paid["payoffs"][0]["chapter"]),
        (&shot, &json!(2))
    );
    assert_eq!(found["open"][0]["setup"]["note"], "Who touches it?");
    assert!(
        queue(&mut ws).is_empty(),
        "the revision queue holds reading marks only"
    );
    let spans = ok(&mut ws, "mark.page", json!({"id": last}));
    assert_eq!(
        (&spans[0]["pays_off"], &spans[0]["setup_label"]),
        (&gun, &json!("The gun"))
    );
}

#[test]
fn a_payoff_keeps_its_setup_through_edits_and_is_an_orphan_once_it_goes() {
    let mut ws = fresh();
    let (_, gun, shot) = gun_and_shot(&mut ws);
    let edit = |note: &str| json!({"id": shot, "kind": "payoff", "note": note});
    ok(&mut ws, "mark.edit", edit("Bang."));
    assert_eq!(
        ledger(&mut ws)["paid"][0]["payoffs"][0]["note"],
        "Bang.",
        "its setup kept"
    );
    ok(&mut ws, "mark.delete", json!({"id": gun}));
    let found = ledger(&mut ws);
    assert_eq!(found["paid"], json!([]));
    assert_eq!(
        found["orphans"][0]["mark"], shot,
        "an orphan once its setup is gone"
    );
    ok(&mut ws, "mark.edit", edit("Still here."));
}

#[test]
fn continuity_flags_open_setups_late_in_the_manuscript_and_orphans() {
    let mut ws = fresh();
    let [first, _, _, last] = book(&mut ws);
    add(&mut ws, &first, "The gun", ("setup", "Early"), None).unwrap();
    let late = add(&mut ws, &last, "The gun", ("setup", "Late"), None).unwrap();
    assert_eq!(
        of(&mut ws, "open_setup"),
        [pair("Scene 4", "")],
        "only the late one"
    );
    add(&mut ws, &last, "went off", ("payoff", ""), Some(&late)).unwrap();
    assert!(of(&mut ws, "open_setup").is_empty(), "paid off");
    ok(&mut ws, "mark.delete", json!({"id": late}));
    assert_eq!(of(&mut ws, "orphan_payoff"), [pair("Scene 4", "")]);
}

#[test]
fn a_payoff_without_a_link_can_still_be_edited() {
    let mut ws = fresh();
    let (_, _, shot) = gun_and_shot(&mut ws);
    let id: wa_domain::MarkId = serde_json::from_value(shot.clone()).unwrap();
    if let Some(wa_domain::MarkRecord::Live(mark)) = ws.state.marks.get_mut(&id) {
        mark.pays_off = None;
    }
    ok(
        &mut ws,
        "mark.edit",
        json!({"id": shot, "kind": "payoff", "note": "Imported."}),
    );
    assert_eq!(
        ledger(&mut ws)["orphans"][0]["note"],
        "Imported.",
        "still an orphan"
    );
}
