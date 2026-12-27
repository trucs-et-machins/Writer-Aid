//! The computer is about to sleep, or just woke (WB-11): the UI saves what is typed, the
//! vault locks.
//!
//! The UI hears [`Event::Sleep`], saves and sends `vault.lock`. Whatever it does, the vault is
//! locked after [`GRACE`]: page text not saved by then stays in the UI's save queue and is
//! saved after the next unlock, as with every lock the UI does not ask for.

use std::thread;
use std::time::{Duration, Instant};

use wa_domain::Timestamp;

use super::{Event, Session, SessionManager, vault};

/// How long the UI has to save and lock. Below the 5 seconds logind lets an app delay sleep.
pub(crate) const GRACE: Duration = Duration::from_secs(3);
/// How often the wait looks whether the vault is locked.
const LOOK_EVERY: Duration = Duration::from_millis(20);
/// A nap of the timer thread that took this much longer than asked: the computer slept.
const JUMP_MS: i64 = 30_000;

/// Whether the computer slept between `before` and `now`, the ends of a short nap of a
/// thread. Wall-clock time keeps counting during sleep; the nap itself does not end.
pub(crate) const fn slept(before: Timestamp, now: Timestamp) -> bool {
    now.millis().saturating_sub(before.millis()) >= JUMP_MS
}

/// Has the UI save and lock, and locks without it after `grace`. Returns once locked; at
/// once if no vault is open. Never on the main thread, which carries the UI's calls.
pub(crate) fn lock_for_sleep(manager: &SessionManager, grace: Duration) {
    let Some(locks) = open_since(manager) else {
        return;
    };
    let started = Instant::now();
    manager.emit(Event::Sleep);
    while open_since(manager) == Some(locks) {
        if started.elapsed() >= grace {
            log::warn!("the interface did not lock in time: locking without it");
            vault::lock_now(manager);
            return;
        }
        thread::sleep(LOOK_EVERY);
    }
}

/// The count of locks when the vault now open was opened; `None` while it is not open.
fn open_since(manager: &SessionManager) -> Option<u64> {
    let inner = manager.lock();
    matches!(inner.session, Session::Unlocked(_)).then_some(inner.locks)
}
