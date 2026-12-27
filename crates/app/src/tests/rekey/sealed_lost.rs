//! Captures sealed in a generation that lost a rival re-key (ADR 0026, 0030): the laptop
//! re-keys offline, the phone's re-key wins, and what the laptop sealed while locked must
//! reach the winner, whatever a damaged file does.

use serde_json::Value;
use wa_api::{RemoveOldVault, StartRekey};
use wa_vault::fsx;

use super::super::Device;
use super::super::join::{save, unlock};
use super::super::lineage::{PAGE, count};
use super::super::remote::Cloud;
use super::super::sealed::{captures, lock, seal, seal_next, text_of, titles, waiting, was_files};
use super::flow::{confirm, start};
use super::left_out::alone;
use super::second::{NEWER, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, relock, sync};
use crate::fence::Fence;
use crate::paths::Slot;

/// The passphrase of the laptop's own, losing re-key.
pub(super) const MINE: &str = "the laptop's own synthetic passphrase";

/// A laptop whose re-key lost to the phone's, which it knows; locked.
fn loser(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = lost(cloud);
    lock(&laptop);
    (laptop, phone)
}

/// [`loser`], with the laptop still open on its losing generation.
pub(super) fn lost(cloud: &Cloud) -> (Device, Device) {
    let (laptop, phone) = rekeyed_once(cloud);
    let first = cloud.raw()[FIRST].clone();
    start_again(&phone).unwrap();
    confirm(&phone);
    let winner = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    let call = StartRekey {
        current: NEW.to_owned(),
        new: MINE.to_owned(),
    };
    laptop.ask(&call).unwrap();
    confirm(&laptop);
    sync(&laptop, cloud);
    cloud.store_raw(FIRST, &winner);
    sync(&laptop, cloud);
    (laptop, phone)
}

#[test]
fn captures_sealed_by_the_loser_reach_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = loser(&cloud);
    unlock(&laptop, MINE).unwrap();
    lock(&laptop);
    let text = "Sealed after the first unlock\nkept whole";
    seal(&laptop, text).unwrap();
    assert!(
        unlock(&laptop, NEWER).is_err(),
        "it asks for the old one first"
    );
    assert_eq!(waiting(&laptop).waiting, 1, "nothing lost by the refusal");
    unlock(&laptop, MINE).unwrap();
    assert_eq!(waiting(&laptop).waiting, 1, "it waits for the winner");
    relock(&laptop, NEWER).unwrap();
    let found = captures(&laptop);
    assert_eq!(found.len(), 1, "filed once in the winner");
    assert_eq!(text_of(&laptop, found[0].id), text);
    assert_eq!(waiting(&laptop).waiting, 0);
    for device in [&laptop, &phone, &laptop, &phone] {
        sync(device, &cloud);
    }
    assert_eq!(titles(&phone), ["Sealed after the first unlock"]);
}

#[test]
fn a_removal_that_finds_a_rival_rekey_leaves_older_captures_for_the_winner() {
    let cloud = Cloud::default();
    let laptop = alone();
    cloud.link(&laptop).unwrap();
    start(&laptop).unwrap();
    confirm(&laptop);
    let theirs = Cloud::default();
    for (path, bytes) in cloud.raw() {
        theirs.store_raw(&path, &bytes);
    }
    lock(&laptop);
    seal(&laptop, "Waiting in the first generation").unwrap();
    let sealed = was_files(&laptop).remove(0);
    let waiting_file = std::fs::read(&sealed).unwrap();
    relock(&laptop, NEW).unwrap();
    sync(&laptop, &cloud);
    assert!(!sealed.exists(), "filed at the unlock");
    let call = StartRekey {
        current: NEW.to_owned(),
        new: MINE.to_owned(),
    };
    laptop.ask(&call).unwrap();
    confirm(&laptop);
    sync(&laptop, &cloud);
    fsx::write_atomic(&sealed, &waiting_file).unwrap();
    let phone = Device::new(Fence::Dev);
    theirs.link(&phone).unwrap();
    unlock(&phone, NEW).unwrap();
    sync(&phone, &theirs);
    start_again(&phone).unwrap();
    for (path, bytes) in theirs.raw() {
        cloud.store_raw(&path, &bytes);
    }
    laptop.ask(&RemoveOldVault).unwrap_err();
    assert!(sealed.exists(), "still in the slot the winner opens");
    relock(&laptop, NEWER).unwrap();
    assert_eq!(waiting(&laptop).waiting, 0, "filed by the winner");
}

#[test]
fn a_damaged_capture_never_stops_the_loser_from_following() {
    let cloud = Cloud::default();
    let (laptop, _phone) = loser(&cloud);
    seal(&laptop, "Damaged").unwrap();
    let damaged = was_files(&laptop).remove(0);
    fsx::write_atomic(&damaged, b"not a capture").unwrap();
    seal_next(&laptop, "Good").unwrap();
    unlock(&laptop, MINE).unwrap();
    assert!(!damaged.exists(), "moved out of the losing slot");
    let moved = waiting(&laptop);
    assert_eq!(
        (moved.waiting, moved.damaged),
        (1, 1),
        "still damaged there"
    );
    relock(&laptop, NEWER).unwrap();
    assert_eq!(titles(&laptop), ["Good"]);
    let state = waiting(&laptop);
    assert_eq!((state.waiting, state.unreadable), (0, 1), "kept, counted");
    let kept = super::super::files_under(laptop.dir.path());
    let kept = kept.iter().filter(|(_, bytes)| bytes == b"not a capture");
    assert_eq!(kept.count(), 1, "unchanged");
}

#[test]
fn the_losing_passphrase_never_brings_the_loser_back() {
    let cloud = Cloud::default();
    let (laptop, _phone) = loser(&cloud);
    unlock(&laptop, MINE).unwrap();
    relock(&laptop, NEWER).unwrap();
    relock(&laptop, NEWER).unwrap();
    let winner = laptop.manager.paths.slot();
    lock(&laptop);
    assert!(unlock(&laptop, MINE).is_err(), "not the vault in use");
    assert_eq!(laptop.manager.paths.slot(), winner);
}

#[test]
fn a_capture_taken_while_the_losing_vault_is_open_reaches_the_winner() {
    let cloud = Cloud::default();
    let (laptop, _phone) = loser(&cloud);
    unlock(&laptop, MINE).unwrap();
    let state = seal(&laptop, "Typed, then unlocked").unwrap();
    assert_eq!(state.waiting, 1, "sealed for the winner, not filed here");
    crate::shared::receive(&laptop.manager, vec!["Shared".to_owned()], false, 0);
    assert_eq!(waiting(&laptop).waiting, 2);
    relock(&laptop, NEWER).unwrap();
    let mut found = titles(&laptop);
    found.sort();
    assert_eq!(found, ["Shared", "Typed, then unlocked"]);
}

#[test]
fn what_was_written_after_winning_again_survives_losing_again() {
    let cloud = Cloud::default();
    let (laptop, _phone) = loser(&cloud);
    let winner = cloud.raw()[FIRST].clone();
    unlock(&laptop, MINE).unwrap();
    assert!(crate::paths::lost_note(&laptop.manager.paths).is_file());
    let mut stub: Value = serde_json::from_slice(&winner).unwrap();
    let Slot::Later(id) = laptop.manager.paths.slot() else {
        panic!("a later generation");
    };
    stub["moved"] = format!("v3/{}", crate::sync::rekeyed::generation(id)).into();
    cloud.store_raw(FIRST, &serde_json::to_vec(&stub).unwrap());
    sync(&laptop, &cloud);
    let text = "Written after it won again.";
    save(&laptop, PAGE, text);
    sync(&laptop, &cloud);
    cloud.store_raw(FIRST, &winner);
    sync(&laptop, &cloud);
    relock(&laptop, NEWER).unwrap();
    for _round in 0..3 {
        sync(&laptop, &cloud);
    }
    assert_eq!(count(&laptop, text), 1, "kept as a copy");
}
