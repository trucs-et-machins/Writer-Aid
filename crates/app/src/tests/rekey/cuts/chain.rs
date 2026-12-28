//! The darlings jar over three generations, the last two lost to a rival (ADR 0037).

use std::fs;

use wa_api::{EmptyCuts, LockVault, StartRekey};
use wa_vault::fsx;

use crate::cuts::files::folder;
use crate::tests::Device;
use crate::tests::cuts::{cut, cut_files, list, passage, texts};
use crate::tests::join::unlock;
use crate::tests::rekey::flow::confirm;
use crate::tests::rekey::sealed_lost::MINE;
use crate::tests::rekey::second::{NEWER, start_again};
use crate::tests::rekey::second_safety::{FIRST, rekeyed_once};
use crate::tests::rekey::{NEW, relock, sync};
use crate::tests::remote::Cloud;

const MINE2: &str = "the laptop's second losing synthetic passphrase";

fn rekey(device: &Device, current: &str, new: &str) {
    let call = StartRekey {
        current: current.to_owned(),
        new: new.to_owned(),
    };
    device.ask(&call).unwrap();
    confirm(device);
}

/// Laptop: first -> L1 -> L2; the phone's P (from first) wins. `blocked`: the cut of L1 could
/// not be moved to L2 (full disk).
fn three(blocked: bool) {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    laptop.ask(&EmptyCuts).unwrap();
    let first = cloud.raw()[FIRST].clone();
    start_again(&phone).unwrap();
    confirm(&phone);
    let winner = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    rekey(&laptop, NEW, MINE);
    cut(&laptop, "Gull");
    let old = cut_files(&laptop).remove(0);
    let bytes = fs::read(&old).unwrap();
    rekey(&laptop, MINE, MINE2);
    let moved = cut_files(&laptop).remove(0);
    assert_ne!(old, moved);
    if blocked {
        fs::remove_file(&moved).unwrap();
        fs::create_dir_all(&moved).unwrap();
        fsx::write_atomic(&old, &bytes).unwrap();
        relock(&laptop, MINE2).unwrap();
    }
    assert_eq!(texts(&laptop), [passage("Gull")], "seen in L2");
    sync(&laptop, &cloud);
    cloud.store_raw(FIRST, &winner);
    sync(&laptop, &cloud);
    relock(&laptop, MINE2).unwrap();
    assert_eq!(texts(&laptop), [passage("Gull")], "seen by the loser");
    if blocked {
        fs::remove_dir(&moved).unwrap();
        relock(&laptop, MINE2).unwrap();
    }
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, NEWER).unwrap();
    sync(&laptop, &cloud);
    relock(&laptop, NEWER).unwrap();
    assert_eq!(
        (texts(&laptop), list(&laptop).unreadable),
        (vec![passage("Gull")], 0),
        "in the winner"
    );
}

#[test]
fn three_generations_then_lost() {
    three(false);
}

#[test]
fn a_cut_stuck_in_a_middle_generation_reaches_the_winner_or_holds_it_back() {
    three(true);
}

#[test]
fn emptied_leaves_nothing_but_the_days() {
    let cloud = Cloud::default();
    let (laptop, _phone) = rekeyed_once(&cloud);
    cut(&laptop, "Gull");
    let dir = folder(&laptop.manager.paths);
    fsx::write_atomic(&dir.join("left.tmp-write"), b"x").unwrap();
    laptop.ask(&EmptyCuts).unwrap();
    let names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(names, ["days.sealed"]);
}
