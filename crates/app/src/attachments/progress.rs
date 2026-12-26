//! What the UI hears while a picked picture is cleaned: [`Event::Picture`], for the newest
//! import of the vault that is still open, and only once the cleaning takes a while.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use wa_api::PictureProgress;

use crate::session::{Event, SessionManager, picked};

/// How long a cleaning runs before it tells anything: a short one never does.
pub(crate) const QUIET: Duration = Duration::from_millis(500);

/// The longest pause between two reports that still holds off the idle lock: the shortest idle
/// limit there is. After a longer one (the computer slept) the idle lock decides alone.
const PAUSE_MS: i64 = 30_000;

/// Numbers the picture imports, so an earlier one knows when it was replaced.
#[derive(Debug, Default)]
pub(crate) struct Imports(AtomicU64);

impl Imports {
    /// Numbers an import that begins; it is then the newest.
    fn begin(&self) -> u64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }

    /// Whether no import began after number `import`.
    fn is_newest(&self, import: u64) -> bool {
        self.0.load(Ordering::Relaxed) == import
    }
}

/// The progress of one import.
pub(crate) struct Teller<'a> {
    manager: &'a SessionManager,
    /// The lock count of the vault the picture was picked in.
    mark: u64,
    /// The number of this import; a later import has a higher one.
    number: u64,
    /// The token of the pick being imported.
    token: &'a str,
    started: Instant,
    quiet: Duration,
}

impl<'a> Teller<'a> {
    /// Begins the newest import, of the pick `token` made in the vault open at `mark`. It is
    /// silent for `quiet`.
    pub(crate) fn begin(
        manager: &'a SessionManager,
        mark: u64,
        token: &'a str,
        quiet: Duration,
    ) -> Self {
        Self {
            manager,
            mark,
            number: manager.imports.begin(),
            token,
            started: Instant::now(),
            quiet,
        }
    }

    /// The cleaning is at `percent`. Silent after a lock and once a later import began. The
    /// writer is waiting for this, so it holds off the idle lock, as the next call would; it
    /// never holds off any other lock. The event goes out with no session lock held.
    pub(crate) fn tell(&self, percent: u8) {
        if self.started.elapsed() < self.quiet || !self.stands() {
            return;
        }
        self.manager.emit(Event::Picture(PictureProgress {
            token: self.token.to_owned(),
            percent,
        }));
    }

    /// Whether this is still the newest import, into a vault still open; records activity if so.
    fn stands(&self) -> bool {
        if !self.manager.imports.is_newest(self.number) {
            return false;
        }
        let now = self.manager.clock.now();
        let mut inner = self.manager.lock();
        let open = picked::open_at(&mut inner, self.mark).is_ok();
        if open && now.millis().saturating_sub(inner.activity.millis()) < PAUSE_MS {
            inner.activity = now;
        }
        open
    }
}
