//! The two background threads: auto-lock (idle, and after the computer slept) and the sync tick.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use wa_domain::Timestamp;

use crate::session::{self, SessionManager, sleep};
use crate::sync;

/// How often the idle and background timers are checked, and a wake noticed.
const LOCK_EVERY: Duration = Duration::from_secs(1);
/// How often the sync thread looks for a due round.
const SYNC_EVERY: Duration = Duration::from_secs(1);

/// Starts both threads; they end after [`SessionManager::shutdown`].
pub(crate) fn spawn(manager: &Arc<SessionManager>) {
    start("wa-auto-lock", manager, LOCK_EVERY, after_nap);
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

/// The auto-lock thread's work after each nap that began at `before`.
///
/// If the computer slept meanwhile (every desktop; Linux locks before, `shell/suspend.rs`),
/// the UI saves and locks first, so the idle limit never locks ahead of it. Phones pause
/// the app instead: the background rule covers them.
pub(crate) fn after_nap(manager: &SessionManager, before: Timestamp) {
    if !cfg!(mobile) && sleep::slept(before, manager.clock.now()) {
        log::info!("the computer slept: locking");
        sleep::lock_for_sleep(manager, sleep::GRACE);
    }
    session::check_idle(manager);
}
