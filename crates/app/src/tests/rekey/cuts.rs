//! The darlings jar across a re-key (ADR 0037): made here, made elsewhere, one this device
//! lost, and the removal of the old folder. A stop at any step loses no cut.

mod chain;

use std::fs;
use std::path::PathBuf;

use wa_api::{ApiError, DeleteCut, EmptyCuts, LockVault, RemoveOldVault};
use wa_vault::fsx;

use super::super::cuts::{cut, cut_files, list, passage, texts};
use super::super::join::unlock;
use super::super::lineage::{pair, settle};
use super::super::remote::Cloud;
use super::super::{Device, PASSPHRASE};
use super::flow::{confirm, start};
use super::left_out::alone;
use super::sealed_lost::{MINE, lost};
use super::second::{NEWER, start_again};
use super::{NEW, rekey_place, relock, sync};
use crate::cuts::files::folder;
use crate::fence::Fence;
use crate::paths::{Paths, Slot};
use crate::session::follow::losing_base;

/// `device` without the cuts that setting it up made in the demo's prose.
fn emptied(device: Device) -> Device {
    device.ask(&EmptyCuts).unwrap();
    device
}

/// The cut files of one slot.
fn in_slot(paths: &Paths, slot: Slot) -> Vec<PathBuf> {
    let dir = folder(&paths.at(slot));
    let found = fs::read_dir(dir).map(|all| all.map(|entry| entry.unwrap().path()).collect());
    let mut found: Vec<PathBuf> = found.unwrap_or_default();
    found.retain(|path| path.extension().is_some_and(|ext| ext == "cut"));
    found
}

/// A phone holding the cut "Gull", which met a re-key made on another device.
fn stale() -> (Cloud, Device) {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    rekey_place(&cloud, &laptop).publish(&cloud);
    cut(&phone, "Gull");
    sync(&phone, &cloud);
    (cloud, phone)
}

#[test]
fn a_rekey_made_here_moves_every_cut_and_its_days() {
    let device = emptied(alone());
    cut(&device, "Gull");
    for _ in 0..10 {
        device.manager.clock.advance(86_400_000);
        crate::cuts::tick(&device.manager);
    }
    cut(&device, "Tern");
    start(&device).unwrap();
    confirm(&device);
    assert_eq!(texts(&device), [passage("Gull"), passage("Tern")]);
    let left: Vec<u32> = list(&device).cuts.iter().map(|cut| cut.days_left).collect();
    assert_eq!(left, [90, 80], "the days go on");
    assert_eq!(in_slot(&device.manager.paths, Slot::V2).len(), 0, "moved");
    start_again(&device).unwrap();
    confirm(&device);
    relock(&device, NEWER).unwrap();
    assert_eq!(texts(&device).len(), 2, "and by the next one");
    device.ask(&RemoveOldVault).unwrap();
    relock(&device, NEWER).unwrap();
    assert_eq!(texts(&device).len(), 2, "without the old folders");
}

#[test]
fn a_followed_rekey_moves_the_cuts_whichever_passphrase_comes_first() {
    for old_first in [false, true] {
        let (_cloud, phone) = stale();
        if old_first {
            relock(&phone, PASSPHRASE).unwrap();
            cut(&phone, "Tern");
        }
        relock(&phone, NEW).unwrap();
        assert!(texts(&phone).contains(&passage("Gull")), "{old_first}");
        assert_eq!(texts(&phone).len(), 1 + usize::from(old_first));
        assert_eq!(in_slot(&phone.manager.paths, Slot::V2).len(), 0, "moved");
    }
}

#[test]
fn a_stop_before_the_old_file_went_leaves_one_cut() {
    let (_cloud, phone) = stale();
    let old = in_slot(&phone.manager.paths, Slot::V2).remove(0);
    let bytes = fs::read(&old).unwrap();
    relock(&phone, NEW).unwrap();
    fsx::write_atomic(&old, &bytes).unwrap();
    let phone = phone.restart(Fence::Dev);
    unlock(&phone, NEW).unwrap();
    assert_eq!(texts(&phone), [passage("Gull")], "once");
    assert_eq!(cut_files(&phone).len(), 1, "in one place");
}

#[test]
fn a_cut_that_cannot_be_moved_is_still_read_and_holds_the_old_folder() {
    let device = emptied(alone());
    cut(&device, "Gull");
    start(&device).unwrap();
    confirm(&device);
    let paths = &device.manager.paths;
    let moved = in_slot(paths, Slot::V3).remove(0);
    let sealed = fs::read(&moved).unwrap();
    let old = folder(&paths.at(Slot::V2)).join(moved.file_name().unwrap());
    let key = {
        let mut inner = device.manager.lock();
        let vault = inner
            .session
            .unlocked_mut()
            .unwrap()
            .workspace
            .store()
            .shared();
        let id = wa_vault::Vault::read_header(&paths.at(Slot::V2).vault()).unwrap();
        let older = wa_vault::open_previous(&vault, &paths.at(Slot::V2).vault(), id.vault_id());
        older.unwrap().seal(&vault.open(&sealed).unwrap()).unwrap()
    };
    fsx::write_atomic(&old, &key).unwrap();
    fs::remove_file(&moved).unwrap();
    fs::create_dir_all(&moved).unwrap();
    relock(&device, NEW).unwrap();
    assert_eq!(texts(&device), [passage("Gull")], "read where it is");
    let refused = device.ask(&RemoveOldVault).unwrap_err();
    let ApiError::Invalid(why) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("nothing was removed"), "{why}");
    assert!(old.is_file(), "still there");
    fs::remove_dir(&moved).unwrap();
    device.ask(&RemoveOldVault).unwrap();
    relock(&device, NEW).unwrap();
    assert_eq!(texts(&device), [passage("Gull")], "moved once it could be");
    assert!(
        !folder(&device.manager.paths.at(Slot::V2)).exists(),
        "swept"
    );
}

#[test]
fn an_unreadable_cut_outlives_the_old_folder_and_stays_counted() {
    let device = emptied(alone());
    cut(&device, "Gull");
    let damaged = cut_files(&device).remove(0);
    fsx::write_atomic(&damaged, b"damaged").unwrap();
    start(&device).unwrap();
    confirm(&device);
    assert_eq!(list(&device).unreadable, 1, "told after the re-key");
    device.ask(&RemoveOldVault).unwrap();
    relock(&device, NEW).unwrap();
    assert_eq!(list(&device).unreadable, 1, "and after the removal");
    let kept = cut_files(&device);
    assert_eq!(kept.len(), 1);
    assert_eq!(fs::read(&kept[0]).unwrap(), b"damaged", "as it was");
}

#[test]
fn cuts_made_in_a_generation_that_lost_reach_the_winner() {
    let cloud = Cloud::default();
    let laptop = emptied(lost(&cloud).0);
    cut(&laptop, "Gull");
    relock(&laptop, MINE).unwrap();
    assert_eq!(texts(&laptop), [passage("Gull")], "still seen by the loser");
    cut(&laptop, "Tern");
    sync(&laptop, &cloud);
    cut(&laptop, "Skua");
    relock(&laptop, NEWER).unwrap();
    let all = ["Gull", "Skua", "Tern"].map(passage);
    assert_eq!(texts(&laptop), all, "every one");
    relock(&laptop, NEWER).unwrap();
    assert_eq!(texts(&laptop), all, "for good");
}

#[test]
fn a_cut_left_by_a_crash_of_the_loser_holds_it_back_with_the_reason() {
    let cloud = Cloud::default();
    let laptop = emptied(lost(&cloud).0);
    cut(&laptop, "Gull");
    let laptop = laptop.restart(Fence::Dev);
    let refused = unlock(&laptop, NEWER).unwrap_err();
    let ApiError::Invalid(why) = refused else {
        panic!("{refused:?}");
    };
    assert!(why.contains("long cuts"), "{why}");
    assert_eq!(cut_files(&laptop).len(), 1, "nothing lost by the refusal");
    unlock(&laptop, MINE).unwrap();
    relock(&laptop, NEWER).unwrap();
    assert_eq!(texts(&laptop), [passage("Gull")]);
}

#[test]
fn a_cut_deleted_or_undone_in_the_losing_generation_does_not_come_back() {
    let cloud = Cloud::default();
    let laptop = emptied(lost(&cloud).0);
    cut(&laptop, "Gull");
    relock(&laptop, MINE).unwrap();
    let id = list(&laptop).cuts[0].id;
    laptop.ask(&DeleteCut { id }).unwrap();
    assert_eq!(cut_files(&laptop).len(), 0, "in no slot");
    relock(&laptop, NEWER).unwrap();
    assert_eq!(texts(&laptop).len(), 0);
}

#[test]
fn a_damaged_cut_never_stops_the_loser_from_following() {
    let cloud = Cloud::default();
    let laptop = emptied(lost(&cloud).0);
    cut(&laptop, "Gull");
    let damaged = cut_files(&laptop).remove(0);
    fsx::write_atomic(&damaged, b"damaged").unwrap();
    relock(&laptop, NEWER).unwrap();
    assert_eq!(list(&laptop).unreadable, 1, "kept and counted");
}

#[test]
fn a_stop_or_a_full_disk_while_moving_to_the_winner_loses_nothing() {
    let cloud = Cloud::default();
    let laptop = emptied(lost(&cloud).0);
    cut(&laptop, "Gull");
    let ours = cut_files(&laptop).remove(0);
    let bytes = fs::read(&ours).unwrap();
    let base = losing_base(&laptop.manager.paths).unwrap().unwrap();
    let blocked = folder(&base).join(ours.file_name().unwrap());
    fs::create_dir_all(&blocked).unwrap();
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, NEWER).unwrap_err();
    assert!(ours.is_file(), "not moved, not lost, and the winner waits");
    fs::remove_dir(&blocked).unwrap();
    unlock(&laptop, MINE).unwrap();
    assert!(blocked.is_file() && !ours.exists(), "moved at the next try");
    fsx::write_atomic(&ours, &bytes).unwrap();
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, NEWER).unwrap_err();
    unlock(&laptop, MINE).unwrap();
    assert_eq!(texts(&laptop), [passage("Gull")], "in both places: once");
    relock(&laptop, NEWER).unwrap();
    assert_eq!(texts(&laptop), [passage("Gull")]);
    assert_eq!(cut_files(&laptop).len(), 1);
}
