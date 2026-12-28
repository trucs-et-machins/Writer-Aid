//! Replacing words in facts by story date (ADR 0038, 0039): every value, or none unnoticed.

use serde_json::{Value, json};

use super::facts::{form, mira, save, text};
use super::replace::{everywhere, find, replace, run, ticks};
use super::replace_undo::{undo, view};
use super::{Ws, fresh};

/// Mira, who wants the old lamp, then from day 14 to break the lamp, and later nothing.
fn world() -> (Ws, Value) {
    let mut ws = fresh();
    let who = mira(&mut ws, &Value::Null);
    save(&mut ws, &who, |meta| {
        meta["fields"]["want"] = text("The old lamp.");
        meta["field_changes"] = json!({"want": [
            {"from": {"day": 14}, "value": text("To break the lamp.")},
            {"from": {"day": 20}},
            {"from": {"day": 30}, "value": text("A new lamp.")}]});
    });
    (ws, who)
}

#[test]
fn every_value_of_a_fact_is_listed_with_its_date_and_replaced() {
    let (mut ws, who) = world();
    let before = view(&ws);
    let what = everywhere("lamp", "lantern");
    let list = find(&mut ws, &what);
    let spots = list["pages"][0]["spots"].as_array().unwrap().iter();
    let labels: Vec<&str> = spots.map(|spot| spot["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Want", "Want, from Day 15", "Want, from Day 31"]);
    let done = run(&mut ws, &what, &ticks(&list));
    let after = form(&ws, &who);
    assert_eq!(after["fields"]["want"], text("The old lantern."));
    let changes = &after["field_changes"]["want"];
    assert_eq!(changes[0]["value"], text("To break the lantern."));
    assert_eq!(changes[1], json!({"from": {"day": 20}}), "nothing known");
    assert_eq!(changes[2]["value"], text("A new lantern."));
    undo(&mut ws, &done).unwrap();
    assert_eq!(view(&ws), before, "taken back whole");
}

#[test]
fn a_fact_that_changed_since_the_list_is_left_alone() {
    let (mut ws, who) = world();
    let what = everywhere("lamp", "lantern");
    let ticked = ticks(&find(&mut ws, &what));
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["want"][0]["from"]["day"] = json!(15);
    });
    let done = run(&mut ws, &what, &ticked);
    assert_eq!(done["skipped"][0]["why"], "changed");
    let kept = form(&ws, &who);
    assert_eq!(kept["fields"]["want"], text("The old lamp."));
    let again = replace(&mut ws, &what);
    save(&mut ws, &who, |meta| {
        meta["field_changes"]["want"][0]["from"]["day"] = json!(16);
    });
    let undone = undo(&mut ws, &again).unwrap();
    assert_eq!(undone["left"][0]["why"], "changed", "undo leaves it too");
}
