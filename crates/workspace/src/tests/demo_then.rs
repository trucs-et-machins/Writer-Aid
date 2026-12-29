//! The demo world, as the app reads it: a change to Iris's want dated at Fog Market's day is
//! true then in that scene, with its new value under the changes of the day (ADR 0038).
#![cfg(feature = "demo")]

use serde_json::{Value, json};

use super::NOW;
use super::facts::save;
use super::{Ws, id_of, ok};
use crate::{MemoryStore, Workspace};

/// The new value of Iris's want, saved from Fog Market.
const CHANGED: &str = "To keep the lamp lit.";

/// Fog Market's story date in the demo fixture: day 3063, at noon.
const FOG_DAY: i64 = 3063;

/// Saves Iris's want as changed in Fog Market on its day, as the details sheet does.
fn change_want_at_fog_market(ws: &mut Ws) -> Value {
    let iris = id_of(ws, "Iris Vantongeren");
    let fog = id_of(ws, "Fog Market");
    save(ws, &iris, |meta| {
        meta["field_changes"]["want"] = json!([{
            "from": {"day": FOG_DAY, "time": "noon"},
            "value": {"type": "text", "value": CHANGED},
            "scene": fog,
        }]);
    });
    fog
}

#[test]
fn iris_is_true_then_in_fog_market_with_the_new_want() {
    let mut ws = Workspace::demo(MemoryStore::default(), NOW).unwrap();
    let fog = change_want_at_fog_market(&mut ws);
    let iris = id_of(&ws, "Iris Vantongeren");
    let lens = ok(&mut ws, "timeline.lens", json!({"id": fog}));
    let sheets = lens["then"].as_array().unwrap();
    let sheet = sheets
        .iter()
        .find(|sheet| sheet["page"]["id"] == iris)
        .expect("Iris is true then in Fog Market");
    let facts = sheet["facts"].as_array().unwrap();
    let want = facts
        .iter()
        .find(|fact| fact["label"] == "Want")
        .expect("the want changed on the scene's day");
    assert_eq!(want["during"][0]["value"], CHANGED, "the new want");
}
