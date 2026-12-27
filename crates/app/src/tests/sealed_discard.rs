//! Damaged sealed captures (WB-75): counted the same after a restart, never against the limit
//! of waiting captures, and removed only when the writer asks.

use std::fs;
use std::path::PathBuf;

use wa_api::{ApiError, DiscardDamaged, SealedInbox};
use wa_vault::fsx;

use super::join::unlock;
use super::sealed::{lock, seal, seal_next, titles, waiting, was_files};
use super::{Device, PASSPHRASE};
use crate::fence::Fence;
use crate::sealed::MAX_WAITING;

/// The counts with `waiting` captures and `damaged` damaged ones.
const fn counts(waiting: u32, damaged: u32) -> SealedInbox {
    SealedInbox {
        ready: true,
        waiting,
        unreadable: damaged,
        damaged,
    }
}

/// An unlocked device that keeps one damaged capture: its file, and its bytes before the damage.
fn with_damaged() -> (Device, PathBuf, Vec<u8>) {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, "Synthetic victim").unwrap();
    let file = was_files(&device).remove(0);
    let good = fs::read(&file).unwrap();
    fsx::write_atomic(&file, b"not a capture").unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(waiting(&device), counts(0, 1));
    (device, file, good)
}

#[test]
fn a_damaged_capture_is_counted_as_such_after_a_restart() {
    let (device, _file, _good) = with_damaged();
    lock(&device);
    let device = device.restart(Fence::Dev);
    assert_eq!(waiting(&device), counts(0, 1), "not waiting");
    assert_eq!(seal(&device, "One more").unwrap(), counts(1, 1));
}

#[test]
fn a_damaged_capture_takes_no_place_among_those_that_may_wait() {
    let (device, file, _good) = with_damaged();
    lock(&device);
    for n in 0..MAX_WAITING {
        seal(&device, &format!("Capture {n}")).unwrap();
    }
    let refused = seal(&device, "One too many");
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    assert!(file.is_file(), "nothing dropped to make room");
}

#[test]
fn only_the_damaged_capture_is_removed_and_only_while_unlocked() {
    let (device, file, _good) = with_damaged();
    lock(&device);
    seal_next(&device, "Good").unwrap();
    assert_eq!(device.ask(&DiscardDamaged), Err(ApiError::Locked));
    assert_eq!(was_files(&device).len(), 2, "both kept while locked");
    unlock(&device, PASSPHRASE).unwrap();
    assert!(file.is_file(), "an unlock never removes it");
    assert_eq!(device.ask(&DiscardDamaged), Ok(counts(0, 0)));
    assert_eq!(was_files(&device), Vec::<PathBuf>::new());
    assert_eq!(titles(&device), ["Good"]);
    let device = device.restart(Fence::Dev);
    assert_eq!(waiting(&device), counts(0, 0));
}

#[test]
fn a_capture_that_opens_again_is_filed_and_not_removed() {
    let (device, file, good) = with_damaged();
    fsx::write_atomic(&file, &good).unwrap();
    assert_eq!(device.ask(&DiscardDamaged), Ok(counts(0, 0)));
    assert_eq!(titles(&device), ["Synthetic victim"]);
}

#[test]
fn a_capture_damaged_since_the_unlock_is_shown_before_it_can_be_removed() {
    let (device, file, _good) = with_damaged();
    let other = file.with_file_name(format!("{}.was", wa_domain::PageId::from_bytes([7; 16])));
    fsx::write_atomic(&other, b"damaged later").unwrap();
    assert_eq!(device.ask(&DiscardDamaged), Ok(counts(0, 1)));
    assert!(other.is_file(), "the writer was not asked about this one");
    assert!(!file.exists());
}
