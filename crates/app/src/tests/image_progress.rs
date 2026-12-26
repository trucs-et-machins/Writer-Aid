//! The `picture` event of a long import: which imports are told, when it stays silent, and what
//! a long cleaning does to the idle lock.

use std::time::Duration;

use wa_api::{ImportImage, LockVault, PictureProgress, SessionState, SetSettings, Settings};

use super::Device;
use super::image_gate::created_current;
use super::image_import::{import_now, pick, png};
use crate::attachments::calls::import_with;
use crate::attachments::import::prepare;
use crate::attachments::progress::{QUIET, Teller};
use crate::session::{Event, check_idle, picked};

/// The progress events `device` sent, oldest first.
fn told(device: &Device) -> Vec<(String, u8)> {
    let events = device.events.lock().expect("events");
    events
        .iter()
        .filter_map(|event| match event {
            Event::Picture(PictureProgress { token, percent }) => Some((token.clone(), *percent)),
            Event::Session(_) | Event::Sync(_) => None,
        })
        .collect()
}

/// A teller for an import that begins now in the open vault and is never silent for its age.
fn begin<'a>(device: &'a Device, token: &'a str) -> Teller<'a> {
    let mark = picked::open_mark(&device.manager).expect("open");
    Teller::begin(&device.manager, mark, token, Duration::ZERO)
}

/// Turns the quick lock on: 30 seconds without a call.
fn quick_lock(device: &Device) {
    let settings = Settings {
        quick_lock: true,
        ..Settings::default()
    };
    device.ask(&SetSettings { settings }).expect("saved");
}

#[test]
fn a_short_import_tells_nothing() {
    let (device, _words) = created_current();
    let started = std::time::Instant::now();
    import_now(&device);
    if started.elapsed() < QUIET {
        assert_eq!(told(&device), []);
    }
}

#[test]
fn a_long_import_tells_its_token_and_percent_until_a_lock() {
    let (device, _words) = created_current();
    let token = pick(&device, png());
    let call = ImportImage {
        token: token.clone(),
        anyway: false,
    };
    import_with(&device.manager, &call, |raw, report| {
        report(5);
        std::thread::sleep(QUIET);
        report(10);
        device.ask(&LockVault).expect("locked");
        report(20);
        prepare(raw, report)
    })
    .expect_err("the vault is locked");
    assert_eq!(told(&device), [(token, 10)]);
}

#[test]
fn an_import_replaced_by_a_later_one_tells_nothing_more() {
    let (device, _words) = created_current();
    let first = begin(&device, "first");
    first.tell(30);
    let second = begin(&device, "second");
    first.tell(60);
    second.tell(10);
    let expected = [("first".to_owned(), 30), ("second".to_owned(), 10)];
    assert_eq!(told(&device), expected);
}

#[test]
fn an_import_of_a_vault_locked_and_opened_again_tells_nothing_more() {
    let (device, _words) = created_current();
    let teller = begin(&device, "before");
    device.ask(&LockVault).expect("locked");
    super::join::unlock(&device, super::PASSPHRASE).expect("unlocked");
    teller.tell(50);
    assert_eq!(told(&device), []);
}

#[test]
fn a_long_cleaning_holds_off_the_idle_lock_only_while_it_goes_on() {
    let (device, _words) = created_current();
    quick_lock(&device);
    let teller = begin(&device, "long");
    for percent in [20, 40, 60] {
        device.manager.clock.advance(20_000);
        teller.tell(percent);
        check_idle(&device.manager);
        assert_eq!(device.state(), SessionState::Unlocked, "at {percent}%");
    }
    device.manager.clock.advance(30_000);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked, "nothing told since");
}

#[test]
fn a_cleaning_that_slept_past_the_idle_limit_does_not_hold_off_the_lock() {
    let (device, _words) = created_current();
    quick_lock(&device);
    let teller = begin(&device, "slept");
    device.manager.clock.advance(3_600_000);
    teller.tell(50);
    check_idle(&device.manager);
    assert_eq!(device.state(), SessionState::Locked);
}

#[test]
fn the_background_locks_during_a_cleaning_all_the_same() {
    let (device, _words) = created_current();
    let teller = begin(&device, "away");
    device.manager.backgrounded();
    for percent in [20, 40, 60, 80] {
        device.manager.clock.advance(20_000);
        teller.tell(percent);
    }
    device.manager.foregrounded();
    assert_eq!(device.state(), SessionState::Locked);
}
