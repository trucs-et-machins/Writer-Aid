//! Marks, setups and payoffs: exact limits, a payoff moved to another setup, and what the
//! ledger and the revision queue list.

use serde_json::{Value, json};
use wa_domain::{MarkId, MarkRecord, PageId};

use crate::tests::marks::{mark, queue, scene};
use crate::tests::{Ws, call, create, fresh, ok, write};

/// Where the text of `scene` says "harbour".
const HARBOUR: usize = 21;

/// Marks the word "harbour" of `page`; `None` when refused.
fn add(ws: &mut Ws, page: &Value, kind: &str, note: &str, pays_off: &Value) -> Option<Value> {
    let args = json!({"page": page, "from": HARBOUR, "to": HARBOUR + 7, "kind": kind, "note": note,
        "pays_off": pays_off});
    call(ws, "mark.add", args).ok()
}

#[test]
fn a_setup_label_holds_120_bytes_and_a_note_4000_and_not_one_more() {
    for (kind, most) in [("setup", 120), ("fix", 4000)] {
        let mut ws = fresh();
        let page = scene(&mut ws);
        let (whole, over) = ("a".repeat(most), "a".repeat(most + 1));
        assert_eq!(add(&mut ws, &page, kind, &over, &Value::Null), None);
        assert!(ws.store().marks.is_empty(), "nothing stored");
        let id = add(&mut ws, &page, kind, &whole, &Value::Null).unwrap();
        let edit = json!({"id": id, "kind": kind, "note": over});
        assert!(call(&mut ws, "mark.edit", edit).is_err(), "an edit too");
        let spans = ok(&mut ws, "mark.page", json!({"id": page}));
        assert_eq!(spans[0]["note"], whole, "kept whole");
    }
}

#[test]
fn a_payoff_can_move_to_another_setup_and_a_setup_never_loses_its_label() {
    let mut ws = fresh();
    let page = scene(&mut ws);
    let [gun, key] =
        ["Gun", "Key"].map(|it| add(&mut ws, &page, "setup", it, &Value::Null).unwrap());
    let shot = add(&mut ws, &page, "payoff", "", &gun).unwrap();
    let moved = json!({"id": shot, "kind": "payoff", "note": "", "pays_off": key});
    ok(&mut ws, "mark.edit", moved);
    let ledger = ok(&mut ws, "ledger.list", Value::Null);
    let (paid, open) = (&ledger["paid"], &ledger["open"]);
    assert_eq!(
        (&paid[0]["setup"]["mark"], &paid[0]["payoffs"][0]["mark"]),
        (&key, &shot)
    );
    assert_eq!(open[0]["setup"]["mark"], gun, "open again");
    let to_payoff = json!({"id": shot, "kind": "payoff", "note": "", "pays_off": shot});
    assert!(
        call(&mut ws, "mark.edit", to_payoff).is_err(),
        "not a setup"
    );
    let blank = json!({"id": gun, "kind": "setup", "note": " "});
    assert!(call(&mut ws, "mark.edit", blank).is_err(), "a blank label");
}

#[test]
fn the_ledger_never_lists_a_reading_mark() {
    let mut ws = fresh();
    let page = scene(&mut ws);
    mark(&mut ws, &page, "Nobody", "fix");
    let ledger = ok(&mut ws, "ledger.list", Value::Null);
    assert_eq!(ledger, json!({"paid": [], "open": [], "orphans": []}));
}

#[test]
fn the_queue_ends_with_versions_whose_page_is_gone() {
    let mut ws = fresh();
    let page = scene(&mut ws);
    let id = mark(&mut ws, &page, "Nobody", "fix");
    let MarkRecord::Live(mut version) = ws.state.marks[&id].clone() else {
        panic!("live");
    };
    version.page = PageId::from_bytes([1; 16]);
    ws.marks()
        .add_copy(MarkId::from_bytes([1; 16]), *version)
        .unwrap();
    for title in ["Tides", "Ashes"] {
        let note = create(&mut ws, "note", title, &Value::Null);
        write(&mut ws, &note, "Ask the ferryman.");
        mark(&mut ws, &note, "ferryman", "check");
    }
    let rows = queue(&mut ws);
    let shown: Vec<(&str, bool)> = rows
        .iter()
        .map(|it| {
            (
                it["page_title"].as_str().unwrap(),
                it["page_gone"].as_bool().unwrap(),
            )
        })
        .collect();
    let expected = [
        ("Scene 1", false),
        ("Ashes", false),
        ("Tides", false),
        ("", true),
    ];
    assert_eq!(
        shown, expected,
        "manuscript, other pages by title, then the gone page"
    );
}
