//! Removing damaged captures, once the writer agreed (WB-75): the only place where a sealed
//! capture is deleted unfiled.

use wa_api::{ApiError, SealedInbox, SessionState};
use wa_vault::fsx;

use super::marks::{self, Marks};
use super::{drain, files, report};
use crate::error::AppError;
use crate::session::SessionManager;

/// `inbox.discard_damaged`: tries every kept capture once more, then deletes those that were
/// damaged at the last unlock and still are. Anything else stays.
///
/// # Errors
/// [`ApiError::Locked`] or [`ApiError::NoVault`] with no open vault, and the disk's errors.
pub(super) fn damaged(manager: &SessionManager) -> Result<SealedInbox, AppError> {
    let mut inner = manager.lock();
    match inner.session.state() {
        SessionState::Unlocked => {},
        SessionState::Locked => return Err(ApiError::Locked.into()),
        SessionState::NoVault => return Err(ApiError::NoVault.into()),
    }
    let shown: Vec<_> = marks::slots(&manager.paths)
        .into_iter()
        .map(|slot| (Marks::load(&slot).damaged, slot))
        .collect();
    drain::file_waiting(&mut inner, &manager.paths, manager.clock.now());
    let mut removed = 0_usize;
    for (agreed, slot) in shown {
        let still = Marks::load(&slot).damaged;
        for waiting in files::captures(&slot.inbox())? {
            if agreed.contains(&waiting.id) && still.contains(&waiting.id) {
                fsx::remove_optional(&waiting.path)?;
                removed = removed.saturating_add(1);
            }
        }
    }
    log::info!("{removed} damaged captures were removed at the writer's request");
    Ok(report(&manager.paths, &inner))
}
