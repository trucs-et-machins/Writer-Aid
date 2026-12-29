//! The device list, and this device's own file: when it is written again, and that writing it
//! never touches another device's.

use serde_json::json;
use wa_api::{DeviceList, LockAnswer};
use wa_domain::{
    DeviceId, DeviceState, Extra, FOR_PASSPHRASE, LockAck, LockOrder, LockRequest, Timestamp,
    VaultId,
};

use crate::tests::{NOW, Ws, at, fresh, id_of, me, ok, reopened, write};

const HOUR: i64 = 3_600_000;
const NEW_VAULT: VaultId = VaultId::from_bytes([1; 16]);
const OLD_VAULT: VaultId = VaultId::from_bytes([2; 16]);

/// Sync brings in the file of another device.
fn other(ws: &mut Ws, id: u8, name: &str, change: impl FnOnce(&mut DeviceState)) {
    let mut device = DeviceState::new(DeviceId::from_bytes([id; 16]), name.to_owned());
    change(&mut device);
    ws.apply_device(device);
}

fn ack(order: LockOrder, stayed_open: bool) -> LockAck {
    LockAck {
        epoch: order.epoch,
        by: order.by,
        at: NOW,
        stayed_open,
        extra: Extra::new(),
    }
}

/// The devices as the app hears them, checked against what the call answers.
fn listed(ws: &mut Ws) -> DeviceList {
    let list = ws.devices().list();
    let answered = ok(ws, "devices.list", json!(null));
    assert_eq!(json!(list), answered, "the app and the call agree");
    list
}

fn answers(ws: &mut Ws) -> Vec<(String, LockAnswer)> {
    let rows = listed(ws).devices.into_iter();
    rows.map(|row| (row.name, row.answer)).collect()
}

#[test]
fn every_device_is_listed_once_this_one_first_then_by_name() {
    let mut ws = fresh();
    ws.devices().write_state(NOW).unwrap();
    other(&mut ws, 9, "Attic", |_device| {});
    other(&mut ws, 8, "Phone", |_device| {});
    other(&mut ws, 3, "Phone", |_device| {});
    let rows = listed(&mut ws).devices;
    let shown: Vec<(&str, DeviceId, bool)> = rows
        .iter()
        .map(|row| (row.name.as_str(), row.id, row.this_device))
        .collect();
    let id = |n: u8| DeviceId::from_bytes([n; 16]);
    assert_eq!(
        shown,
        [
            ("Desktop", me(), true),
            ("Attic", id(9), false),
            ("Phone", id(3), false),
            ("Phone", id(8), false),
        ]
    );
}

#[test]
fn a_request_to_lock_shows_who_locked_who_stayed_open_and_who_is_silent() {
    let mut ws = fresh();
    for (id, name) in [(1, "A"), (2, "B"), (3, "C")] {
        other(&mut ws, id, name, |_device| {});
    }
    assert!(
        answers(&mut ws)
            .iter()
            .all(|(_name, answer)| *answer == LockAnswer::NotAsked),
        "nothing was asked yet"
    );
    ok(&mut ws, "devices.lock_others", json!({}));
    let order = wa_domain::request_order(&ws.store().devices[&me()]).unwrap();
    other(&mut ws, 1, "A", |device| {
        device.lock_ack = Some(ack(order, false));
    });
    other(&mut ws, 2, "B", |device| {
        device.lock_ack = Some(ack(order, true));
    });
    let expected = [
        ("Desktop", LockAnswer::NotAsked),
        ("A", LockAnswer::Locked),
        ("B", LockAnswer::StillOpen),
        ("C", LockAnswer::Waiting),
    ];
    let expected = expected.map(|(name, answer)| (name.to_owned(), answer));
    assert_eq!(answers(&mut ws), expected);
    assert_eq!(listed(&mut ws).asked, Some(NOW), "when it was asked");
}

fn followed(ws: &mut Ws) -> Vec<Option<bool>> {
    let rows = listed(ws).devices.into_iter();
    rows.map(|row| row.followed).collect()
}

#[test]
fn late_writes_in_the_old_folder_are_told_until_every_device_followed_a_rekey() {
    let mut ws = fresh();
    ws.devices().set_old_waiting(Some(3));
    let in_vault = |vault| move |device: &mut DeviceState| device.vault = Some(vault);
    other(&mut ws, 1, "A", in_vault(NEW_VAULT));
    other(&mut ws, 2, "B", in_vault(OLD_VAULT));
    ws.devices().set_vault(NEW_VAULT, false);
    assert_eq!(followed(&mut ws), [None, None, None], "never re-keyed");
    assert_eq!(listed(&mut ws).old_waiting, None, "no old folder");
    ws.devices().set_vault(NEW_VAULT, true);
    assert_eq!(followed(&mut ws), [Some(true), Some(true), Some(false)]);
    assert_eq!(listed(&mut ws).old_waiting, Some(3), "B is behind");
    other(&mut ws, 2, "B", in_vault(NEW_VAULT));
    assert_eq!(followed(&mut ws), [Some(true); 3]);
    assert_eq!(listed(&mut ws).old_waiting, None, "nobody is behind");
}

/// Whether a sync round at `now` writes this device's file again.
fn rewrites(ws: &mut Ws, now: Timestamp) -> bool {
    let before = ws.store().writes;
    let wrote = ws.devices().note_seen(now).unwrap();
    assert_eq!(ws.store().writes, before + usize::from(wrote), "as it says");
    wrote
}

#[test]
fn a_device_is_shown_current_again_after_exactly_an_hour() {
    let mut ws = fresh();
    assert!(!rewrites(&mut ws, NOW), "a device that only read stays out");
    ws.devices().write_state(NOW).unwrap();
    assert!(!rewrites(&mut ws, NOW), "just written");
    assert!(!rewrites(&mut ws, at(HOUR - 1)), "a moment under an hour");
    assert!(rewrites(&mut ws, at(HOUR)), "an hour");
    assert_eq!(ws.store().devices[&me()].seen, Some(at(HOUR)));
    assert!(rewrites(&mut ws, at(HOUR - 1)), "a clock set back");
}

#[test]
fn a_new_build_or_a_new_vault_is_told_to_the_others_at_once_and_only_once() {
    let mut ws = fresh();
    ws.devices().write_state(NOW).unwrap();
    let mut older = ws.store().devices[&me()].clone();
    older.build = Some("0.4.2".to_owned());
    ws.apply_device(older);
    assert!(rewrites(&mut ws, at(1)), "written by an older build");
    assert!(!rewrites(&mut ws, at(2)), "told");
    ws.devices().set_vault(NEW_VAULT, true);
    assert!(rewrites(&mut ws, at(3)), "it writes in another vault now");
    assert_eq!(ws.store().devices[&me()].vault, Some(NEW_VAULT));
    assert!(!rewrites(&mut ws, at(4)), "told");
    let mut unnamed = reopened(&ws);
    assert!(!rewrites(&mut unnamed, at(5)), "no vault named, no news");
}

#[test]
fn what_a_device_writes_about_itself_leaves_the_others_and_its_own_words_alone() {
    let mut ws = fresh();
    let today = NOW.day(0);
    other(&mut ws, 1, "A", |device| {
        device.days.insert(today, 40);
    });
    let theirs = ws.state.devices[&DeviceId::from_bytes([1; 16])].clone();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "one two three");
    let order = LockOrder {
        epoch: 1,
        by: theirs.device,
    };
    ws.devices().answer_lock(order, false, at(1)).unwrap();
    ws.devices().note_seen(at(2 * HOUR)).unwrap();
    assert_eq!(
        ws.state.devices[&theirs.device], theirs,
        "theirs is as it was"
    );
    let written: Vec<DeviceId> = ws.store().devices.keys().copied().collect();
    assert_eq!(written, [me()], "only its own file is written");
    let mine = &ws.store().devices[&me()];
    assert_eq!(
        mine.days.get(&today),
        Some(&3),
        "its words are still counted"
    );
    assert_eq!(mine.lock_ack.as_ref().map(|ack| ack.epoch), Some(1));
}

#[test]
fn a_request_from_another_device_is_due_with_its_name_until_this_one_answers_it() {
    let mut ws = fresh();
    ok(&mut ws, "devices.lock_others", json!({}));
    assert_eq!(ws.devices().lock_due(), None, "never its own request");
    other(&mut ws, 1, "A", |device| {
        device.lock_request = Some(LockRequest {
            epoch: 5,
            at: at(7),
            purpose: Some(FOR_PASSPHRASE.to_owned()),
            extra: Extra::new(),
        });
    });
    let (due, name) = ws.devices().lock_due().unwrap();
    assert_eq!((name.as_str(), due.at, due.order.epoch), ("A", at(7), 5));
    assert!(due.for_passphrase, "and why");
    ws.devices().answer_lock(due.order, true, at(8)).unwrap();
    assert_eq!(ws.devices().lock_due(), None, "answered");
}

#[test]
fn debug_output_counts_devices_and_never_names_them() {
    let mut ws = fresh();
    for (id, name) in [(1, "A"), (2, "B")] {
        other(&mut ws, id, name, |_device| {});
    }
    assert_eq!(format!("{:?}", ws.devices()), "Devices { count: 2 }");
}
