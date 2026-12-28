//! The background threads: auto-lock, the sync tick and, on desktops, noticing a wake.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use wa_domain::Timestamp;

use crate::session::{self, SessionManager, ask};
use crate::sync;

/// How often the idle and background timers are checked.
const LOCK_EVERY: Duration = Duration::from_secs(2);
/// How often a wake is looked for.
const WAKE_EVERY: Duration = Duration::from_secs(1);
/// How often the sync thread looks for a due round.
const SYNC_EVERY: Duration = Duration::from_secs(1);

/// Starts the threads; they end after [`SessionManager::shutdown`].
pub(crate) fn spawn(manager: &Arc<SessionManager>) {
    start("wa-auto-lock", manager, LOCK_EVERY, |manager, _before| {
        auto_lock(manager);
    });
    if !cfg!(mobile) {
        start("wa-wake", manager, WAKE_EVERY, after_nap);
    }
    start("wa-sync", manager, SYNC_EVERY, |manager, _before| {
        sync::tick_sync(manager);
    });
}

fn start(
    name: &str,
    manager: &Arc<SessionManager>,
    every: Duration,
    work: fn(&SessionManager, Timestamp),
) {
    let manager = Arc::clone(manager);
    let started = thread::Builder::new().name(name.to_owned()).spawn(move || {
        while manager.running() {
            let before = manager.clock.now();
            thread::sleep(every);
            work(&manager, before);
        }
    });
    if let Err(err) = started {
        log::error!("a background thread could not start: {err}");
    }
}

/// The idle and background rules, and the days of the jar (ADR 0037). On a desktop the UI saves first; a phone's app is paused by
/// then and saved when it left the screen.
pub(crate) fn auto_lock(manager: &SessionManager) {
    if !cfg!(mobile) && session::is_idle(manager) {
        ask::save_and_lock(manager, ask::GRACE);
    }
    session::check_idle(manager);
    crate::cuts::tick(manager);
}

/// After each nap of the wake thread, begun at `before`: if the computer slept meanwhile, the
/// UI saves and locks. The thread does nothing else, so no sleep passes unseen (Linux locks
/// before, `shell/suspend.rs`). Phones pause the app instead: the background rule covers them.
pub(crate) fn after_nap(manager: &SessionManager, before: Timestamp) {
    if ask::slept(before, manager.clock.now()) {
        log::info!("the computer slept: locking");
        ask::save_and_lock(manager, ask::GRACE);
    }
}
