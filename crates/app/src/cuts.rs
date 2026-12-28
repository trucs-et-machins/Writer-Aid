//! The darlings jar on disk (ADR 0037): long cuts of this device, sealed in `local/cuts/` of
//! the slot in use, one file each. They never sync. A re-key moves them ([`carry`]).

pub(crate) mod carry;
pub(crate) mod files;

use std::path::PathBuf;

use wa_domain::{CutDays, Timestamp};

use self::files::Shelf;
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::losing_base;
use crate::session::{Inner, SessionManager};

/// After an unlock: moves the cuts of older slots to the one in use, hands every cut to the
/// workspace, and lets go of those whose days are over. In a generation that lost to another
/// re-key they stay where they are: the winner opens them there. The caller holds the lock.
pub(crate) fn open(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let keep = inner.settings.cuts.keep;
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    let vault = open.workspace.store().shared();
    let lost = losing_base(paths).is_ok_and(|base| base.is_some());
    if !lost {
        carry::to_current(&vault, paths);
    }
    let mut cuts = Vec::new();
    let mut days: Option<CutDays> = None;
    let mut unreadable = 0_usize;
    for slot in slots(paths).into_iter().rev() {
        let shelf = Shelf::of(&slot);
        let key = carry::key_of(&vault, paths, &slot);
        let (found, failed) = shelf.read_all(key.as_deref());
        cuts.extend(found);
        unreadable = unreadable.saturating_add(failed);
        days = key.and_then(|key| shelf.days(&key)).or(days);
    }
    if unreadable > 0 {
        log::warn!("{unreadable} kept cuts could not be read; they stay");
    }
    let unread = u32::try_from(unreadable).unwrap_or(u32::MAX);
    open.workspace.store_mut().keep_cuts_in(folders(paths));
    let mut jar = open.workspace.cuts();
    jar.open(cuts, days, unread);
    jar.set_keep(keep);
    if let Err(err) = jar.tick(now) {
        log::warn!("the days of the kept cuts could not be counted: {err}");
    }
}

/// While a vault is open: counts a new day and lets go of the cuts whose days are over.
pub(crate) fn tick(manager: &SessionManager) {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    if let Err(err) = open.workspace.cuts().tick(now) {
        log::warn!("the days of the kept cuts could not be counted: {err}");
    }
}

/// How many cuts this device holds, readable or not.
///
/// # Errors
/// The disk's.
pub(crate) fn count(paths: &Paths) -> Result<u32, AppError> {
    let mut all = 0_usize;
    for slot in slots(paths) {
        all = all.saturating_add(Shelf::of(&slot).files()?.len());
    }
    Ok(u32::try_from(all).unwrap_or(u32::MAX))
}

/// The slot in use, then every older one.
fn slots(paths: &Paths) -> Vec<Paths> {
    let mut slots = vec![paths.at(paths.slot())];
    slots.extend(paths.older());
    slots
}

/// The jar's folder in each slot, the one in use first.
fn folders(paths: &Paths) -> Vec<PathBuf> {
    let slots = slots(paths);
    slots.iter().map(files::folder).collect()
}
