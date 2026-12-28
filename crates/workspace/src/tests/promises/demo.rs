//! The demo's staged worlds: its dictionary, the others asked to lock, and after a re-key.

use serde_json::json;
use wa_api::LockAnswer;

use crate::tests::{NOW, Ws, ok};
use crate::{MemoryStore, Workspace};

fn demo() -> Ws {
    Workspace::demo(MemoryStore::default(), NOW).unwrap()
}

#[test]
fn the_demo_dictionary_knows_the_names_of_its_story() {
    let words = ok(&mut demo(), "dictionary.get", json!(null));
    let words = words.as_array().unwrap();
    assert!(words.contains(&json!("Saltwick")), "{words:?}");
}

#[test]
fn asked_to_lock_the_demo_phone_has_locked_and_the_rest_have_not() {
    let mut ws = demo();
    ws.devices().demo_asked(NOW).unwrap();
    let list = ws.devices().list();
    assert_eq!(list.asked, Some(NOW));
    for row in list.devices.iter().skip(1) {
        let expected = if row.name == "Phone" {
            LockAnswer::Locked
        } else {
            LockAnswer::Waiting
        };
        assert_eq!(row.answer, expected, "{}", row.name);
    }
    assert!(list.devices.len() > 2, "a phone and another device");
}

#[test]
fn after_a_rekey_only_the_demo_tablet_is_behind_with_two_late_writes() {
    let mut ws = demo();
    ws.devices().demo_rekeyed();
    let list = ws.devices().list();
    assert_eq!(list.old_waiting, Some(2));
    for row in &list.devices {
        let followed = row.this_device || row.name == "Phone";
        assert_eq!(row.followed, Some(followed), "{}", row.name);
    }
    let mine = ws.state.my_device();
    assert_eq!(mine.vault, ws.state.vault.map(|(vault, _rekeyed)| vault));
}
