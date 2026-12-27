//! Locking around the computer's sleep (WB-11), with a fake UI and a fake clock.

use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use wa_api::{
    CreateVault, GetNewWords, GetSettings, LockOthers, LockVault, Request, SessionState,
    SetSettings,
};
use wa_domain::Timestamp;

use super::Device;
use super::PASSPHRASE;
use super::devices::two;
use super::join::{body, save, unlock};
use super::lineage::{PAGE, pair};
use super::rekey::flow::start;
use super::rekey::{NEW, sync};
use super::remote::Cloud;
use crate::fence::Fence;
use crate::paths::Paths;
use crate::session::ask::{save_and_lock, slept};
use crate::session::{Event, Notify, SessionManager};
use crate::timers::{after_nap, auto_lock};

const NIGHT_MS: i64 = 8 * 3_600_000;
const SOON: Duration = Duration::from_millis(80);
const LATE: Duration = Duration::from_secs(60);

/// How often `device`'s UI was told to save and lock.
fn told(device: &Device) -> usize {
    let events = device.events.lock().unwrap();
    events
        .iter()
        .filter(|event| **event == Event::SaveAndLock)
        .count()
}

#[test]
fn a_ui_that_does_not_answer_is_locked_out_after_the_grace() {
    let (device, _words) = Device::created();
    let started = Instant::now();
    save_and_lock(&device.manager, SOON);
    assert!(started.elapsed() >= SOON, "it had its time");
    assert_eq!(device.state(), SessionState::Locked);
    assert_eq!(told(&device), 1, "asked once");
    let events = device.events.lock().unwrap();
    assert!(
        matches!(events.last(), Some(Event::Session(status)) if status.state == SessionState::Locked),
        "and heard of the lock"
    );
}

#[test]
fn a_locked_vault_neither_waits_nor_tells() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let started = Instant::now();
    save_and_lock(&device.manager, LATE);
    assert!(started.elapsed() < LATE, "at once");
    assert_eq!(told(&device), 0);
}

/// A manager whose UI saves a page, then locks, when told of sleep.
fn answering(dir: &std::path::Path) -> (Arc<SessionManager>, Arc<Mutex<Vec<bool>>>) {
    let me: Arc<OnceLock<Weak<SessionManager>>> = Arc::default();
    let answers: Arc<Mutex<Vec<bool>>> = Arc::default();
    let (ui, seen) = (Arc::clone(&me), Arc::clone(&answers));
    let notify: Notify = Box::new(move |event| {
        let manager = ui.get().and_then(Weak::upgrade);
        let (Event::SaveAndLock, Some(manager)) = (event, manager) else {
            return;
        };
        let seen = Arc::clone(&seen);
        thread::spawn(move || {
            let page = wa_workspace::demo_page_id(PAGE);
            let typed = wa_api::Capture {
                text: format!("Typed just before the lid closed, {page}"),
            };
            for call in [Request::new(&typed), Request::new(&LockVault)] {
                let done = manager.handle(call.unwrap()).is_ok();
                seen.lock().unwrap().push(done);
            }
        });
    });
    let paths = Paths::new(dir.to_path_buf());
    let manager = Arc::new(SessionManager::start(paths, Fence::Dev, notify).unwrap());
    me.set(Arc::downgrade(&manager)).unwrap();
    (manager, answers)
}

#[test]
fn a_ui_that_answers_saves_first_and_sleep_does_not_wait_for_the_grace() {
    let dir = tempfile::tempdir().unwrap();
    let (manager, answers) = answering(dir.path());
    let create = CreateVault {
        passphrase: PASSPHRASE.to_owned(),
    };
    manager.handle(Request::new(&create).unwrap()).unwrap();
    let started = Instant::now();
    save_and_lock(&manager, LATE);
    assert!(started.elapsed() < LATE, "as soon as it is locked");
    drop(manager);
    let device = Device::on(dir, Fence::Dev);
    assert_eq!(device.state(), SessionState::Locked);
    unlock(&device, PASSPHRASE).unwrap();
    let kept = super::sealed::titles(&device);
    assert!(
        kept.iter()
            .any(|title| title.starts_with("Typed just before")),
        "saved before the lock: {kept:?}"
    );
    assert_eq!(answers.lock().unwrap().first(), Some(&true));
}

#[test]
fn a_short_sleep_locks_at_wake_long_before_the_idle_limit() {
    let (device, _words) = Device::created();
    save(&device, PAGE, "Saved before the sleep.");
    let before = device.manager.clock.now();
    device.manager.clock.advance(60_000);
    after_nap(&device.manager, before);
    assert_eq!(told(&device), 1, "the UI saves first");
    assert_eq!(device.state(), SessionState::Locked);
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(body(&device, PAGE), "Saved before the sleep.");
}

#[test]
fn a_long_sleep_still_lets_the_ui_save_before_the_idle_limit_locks() {
    let (device, _words) = Device::created();
    let before = device.manager.clock.now();
    device.manager.clock.advance(NIGHT_MS);
    after_nap(&device.manager, before);
    assert_eq!(told(&device), 1, "not locked by the idle limit first");
    assert_eq!(device.state(), SessionState::Locked);
}

#[test]
fn an_ordinary_nap_locks_nothing() {
    let (device, _words) = Device::created();
    let mut settings = device.ask(&GetSettings).unwrap();
    settings.auto_lock_minutes = 60;
    device.ask(&SetSettings { settings }).unwrap();
    let before = device.manager.clock.now();
    device.manager.clock.advance(1_100);
    after_nap(&device.manager, before);
    assert_eq!((device.state(), told(&device)), (SessionState::Unlocked, 0));
}

#[test]
fn only_a_long_jump_forward_is_a_sleep() {
    let at = Timestamp::from_millis;
    assert!(!slept(at(0), at(1_000)), "the nap asked for");
    assert!(!slept(at(0), at(29_999)), "a busy computer");
    assert!(slept(at(0), at(30_000)), "asleep");
    assert!(!slept(at(NIGHT_MS), at(0)), "a clock set back");
}

#[test]
fn a_lock_during_a_rekey_is_not_undone_by_its_end() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud);
    let laptop = Arc::new(laptop);
    let asleep = Arc::clone(&laptop);
    cloud.on_round_call(move || {
        let sending = asleep.manager.lock().rekey.total > 0;
        if sending {
            save_and_lock(&asleep.manager, SOON);
        }
        sending
    });
    sync(&laptop, &cloud);
    start(&laptop).unwrap();
    assert_eq!(told(&laptop), 1, "it slept while files were sent");
    assert_eq!(laptop.state(), SessionState::Locked, "and stays locked");
    unlock(&laptop, NEW).unwrap();
    let words = laptop.ask(&GetNewWords).unwrap();
    assert_eq!(
        words.len(),
        24,
        "the new words are shown at the next unlock"
    );
}

#[test]
fn the_idle_limit_lets_the_ui_save_first() {
    let (device, _words) = Device::created();
    auto_lock(&device.manager);
    assert_eq!(told(&device), 0, "not idle");
    device.manager.clock.advance(NIGHT_MS);
    auto_lock(&device.manager);
    assert_eq!((device.state(), told(&device)), (SessionState::Locked, 1));
}

#[test]
fn a_lock_request_still_syncing_never_locks_a_vault_unlocked_since() {
    let cloud = Cloud::default();
    let (laptop, phone) = two(&cloud);
    laptop.ask(&LockOthers::default()).unwrap();
    sync(&laptop, &cloud);
    sync(&phone, &cloud);
    let phone = Arc::new(phone);
    let (writer, place) = (Arc::clone(&phone), cloud.clone());
    cloud.on_round_call(move || {
        save_and_lock(&writer.manager, SOON);
        unlock(&writer, PASSPHRASE).unwrap();
        writer.manager.lock().live = Some(Box::new(place.clone()));
        true
    });
    save(&phone, PAGE, "Written before the request was obeyed.");
    phone.ask(&LockVault).unwrap();
    assert_eq!(told(&phone), 1, "the lock came during the sync");
    assert_eq!(
        phone.state(),
        SessionState::Unlocked,
        "the new session stays"
    );
}
