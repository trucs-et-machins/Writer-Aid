//! Setups and payoffs a fixture holds (ADR 0025, from `format-2-g`): a paid-off setup, an
//! open one, and an orphan payoff whose setup was deleted, so its marker is built on it.

use serde_json::{Value, json};
use wa_domain::MarkRecord;
use wa_workspace::Store as _;

use super::cases::id;
use crate::store::VaultStore;

fn story(number: u8, page: u8, kind: &str, note: &str) -> Value {
    let anchor = json!({"quote": "Synthetic text", "prefix": "",
        "suffix": format!(" {page}: é"), "offset": 0, "later": 24});
    json!({"state": "live", "id": id(number), "page": id(page), "kind": kind,
        "note": note, "anchor": anchor, "created": 12, "updated": 13})
}

/// Setup 24 paid off by payoff 25; setup 26 open; payoff 27 of setup 28, which was
/// deleted after it was made.
pub(super) fn fill(store: &mut VaultStore) {
    let paid = story(24, 1, "setup", "A synthetic promise.");
    let mut payoff = story(25, 2, "payoff", "");
    payoff["pays_off"] = json!(id(24));
    payoff["later"] = json!({"deep": [25]});
    let open = story(26, 3, "setup", "An open synthetic promise.");
    let mut orphan = story(27, 4, "payoff", "Its setup is gone.");
    orphan["pays_off"] = json!(id(28));
    let deleted = story(28, 5, "setup", "A deleted synthetic promise.");
    let gone = json!({"state": "gone", "id": id(28), "page": id(5), "deleted": 14});
    for record in [paid, payoff, open, orphan, deleted, gone] {
        let record: MarkRecord = serde_json::from_value(record).unwrap();
        store.put_mark(&record).unwrap();
    }
}
