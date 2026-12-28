//! The darlings jar of this device (ADR 0037): the cuts held while the vault is open.

pub(crate) mod watch;

use core::fmt;
use std::collections::BTreeMap;

use wa_domain::{Cut, CutDays, CutId, Timestamp};

use self::watch::Attempt;
use crate::store::{Store, StoreError};
use crate::workspace::Workspace;

/// How long a failed count of the days waits before it is tried again.
const RETRY_MS: i64 = 3_600_000;

/// The cuts in memory, and what the last save took out.
#[derive(Default)]
pub(crate) struct Jar {
    pub(crate) cuts: BTreeMap<CutId, Cut>,
    pub(crate) days: CutDays,
    /// Files of the jar that could not be read.
    pub(crate) unreadable: u32,
    /// New cuts are not kept: the writer turned the jar off.
    pub(crate) off: bool,
    /// When counting the days failed: it waits an hour, or for the next unlock.
    pub(crate) failed: Option<Timestamp>,
    /// The last save, while a later one may go on with it.
    pub(crate) last: Option<Attempt>,
}

/// The jar of a workspace; from [`Workspace::cuts`].
pub struct Cuts<'a, S> {
    pub(crate) workspace: &'a mut Workspace<S>,
}

impl<S> fmt::Debug for Cuts<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.workspace.state.jar.cuts.len();
        f.debug_struct("Cuts").field("count", &count).finish()
    }
}

impl<S: Store> Cuts<'_, S> {
    /// Takes in what the jar's files held at unlock, `unreadable` files left out. Without
    /// `days` (lost, damaged or a new jar) the count goes on from the newest cut.
    pub fn open(&mut self, cuts: Vec<Cut>, days: Option<CutDays>, unreadable: u32) {
        let newest = cuts.iter().map(|cut| cut.day).max().unwrap_or(0);
        let jar = &mut self.workspace.state.jar;
        jar.days = days.unwrap_or_else(|| CutDays::after_loss(newest));
        jar.cuts = cuts.into_iter().map(|cut| (cut.id, cut)).collect();
        jar.unreadable = unreadable;
        jar.last = None;
        jar.failed = None;
    }

    /// Whether new cuts are kept; those in the jar stay either way.
    pub const fn set_keep(&mut self, keep: bool) {
        self.workspace.state.jar.off = !keep;
    }

    /// Counts the day of `now` if it is a new one, and lets go of the cuts whose days are
    /// over. Cheap on a day already counted.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the count stays as it was then, or a cut stays
    /// until the next call.
    pub fn tick(&mut self, now: Timestamp) -> Result<(), StoreError> {
        let since = |failed: Timestamp| now.millis().saturating_sub(failed.millis());
        let failed = self.workspace.state.jar.failed;
        if failed.is_some_and(|at| (0..RETRY_MS).contains(&since(at))) {
            return Ok(());
        }
        let done = self.count(now);
        self.workspace.state.jar.failed = done.is_err().then_some(now);
        done
    }

    fn count(&mut self, now: Timestamp) -> Result<(), StoreError> {
        let Workspace { state, store } = &mut *self.workspace;
        let mut days = state.jar.days.clone();
        if days.see(now.day(0)) {
            store.put_cut_days(&days)?;
            state.jar.days = days;
        }
        let today = state.jar.days.today();
        let over = |cut: &&Cut| cut.days_left(today) == 0;
        let ids: Vec<CutId> = state.jar.cuts.values().filter(over).map(|c| c.id).collect();
        for id in ids {
            store.drop_cut(id)?;
            state.jar.cuts.remove(&id);
        }
        Ok(())
    }
}
