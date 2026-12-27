//! Captures of a generation that lost to another device's re-key (ADR 0026, 0030). The winner
//! cannot open them, so while the losing vault is open each is sealed again for the older
//! generation both came from, under the same id. Following the winner then files them from
//! that older slot, whose key it holds.

use wa_domain::Timestamp;
use wa_vault::{InboxKey, Vault, Zeroizing, open_inbox, open_previous};

use super::files::{self, Waiting};
use super::marks;
use super::seal_into;
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::losing_base;
use crate::session::{Inner, Session};

/// Why the older slots cannot go yet.
pub(crate) const KEPT: &str = "a capture sealed under the old key could not be moved to the new \
     one: nothing was removed. Free some space, then try again";

/// Moves every capture waiting in the slot in use, open as `losing`, to the slot `base`.
/// One that cannot be moved now stays, and the next unlock tries again.
pub(super) fn to_base(losing: &Vault, paths: &Paths, base: &Paths) {
    match move_all(losing, paths, base) {
        Ok(0) => {},
        Ok(stayed) => log::warn!("{stayed} captures could not be moved for the winning re-key"),
        Err(err) => log::warn!("captures could not be moved for the winning re-key: {err}"),
    }
}

/// [`to_base`], answering how many captures stayed.
fn move_all(losing: &Vault, paths: &Paths, base: &Paths) -> Result<usize, AppError> {
    let found = files::captures(&paths.inbox())?;
    if found.is_empty() {
        return Ok(0);
    }
    let key = key_of(losing, base)?;
    Ok(move_found(Some(losing), &key, &found, base))
}

/// Before the older slots go: moves every capture still waiting in one of them to the slot
/// in use, open as `current`, for the next unlock to file.
///
/// # Errors
/// The disk's, or [`KEPT`] if a capture could not be moved: then no older slot may go.
pub(crate) fn to_current(current: &Vault, paths: &Paths) -> Result<(), AppError> {
    let key = InboxKey::of(current)?;
    let into = paths.at(paths.slot());
    for older in paths.older() {
        let found = files::captures(&older.inbox())?;
        if found.is_empty() {
            continue;
        }
        let id = Vault::read_header(&older.vault())?.vault_id();
        let opened = open_previous(current, &older.vault(), id).ok();
        if move_found(opened.as_ref(), &key, &found, &into) > 0 {
            return Err(AppError::invalid(KEPT));
        }
    }
    Ok(())
}

/// While the vault open lost to another re-key: seals `text` for the winner, as a page filed
/// now could stay behind. `false`, and nothing done, in any other state.
///
/// # Errors
/// The inbox is full, or the errors of sealing or writing the file.
pub(crate) fn seal_if_lost(
    inner: &Inner,
    paths: &Paths,
    text: &str,
    now: Timestamp,
) -> Result<bool, AppError> {
    let Session::Unlocked(open) = &inner.session else {
        return Ok(false);
    };
    let Some(base) = losing_base(paths)? else {
        return Ok(false);
    };
    seal_into(paths, &base, &key_of(open.vault(), &base)?, (text, now))?;
    Ok(true)
}

/// The inbox key of the older slot `base`, whose key `newer` holds.
fn key_of(newer: &Vault, base: &Paths) -> Result<InboxKey, AppError> {
    let id = Vault::read_header(&base.vault())?.vault_id();
    Ok(InboxKey::of(&open_previous(newer, &base.vault(), id)?)?)
}

/// Moves each capture of `found`, sealed for `from`, to the slot `into`; how many stayed.
fn move_found(from: Option<&Vault>, key: &InboxKey, found: &[Waiting], into: &Paths) -> usize {
    let mut stayed = 0_usize;
    for waiting in found {
        if let Err(err) = move_one(from, key, waiting, into) {
            log::warn!("a sealed capture could not be moved to another key: {err}");
            stayed = stayed.saturating_add(1);
        }
    }
    stayed
}

/// Seals one capture again for the slot `into`, then deletes its file. One that does not open moves
/// as it is and is marked there, so it is kept, counted, and never stops the device.
fn move_one(
    from: Option<&Vault>,
    key: &InboxKey,
    waiting: &Waiting,
    into: &Paths,
) -> Result<(), AppError> {
    let opened: Option<Zeroizing<Vec<u8>>> = match files::read_capture(&waiting.path) {
        Ok(sealed) => from.and_then(|vault| open_inbox(vault, &waiting.id, &sealed).ok()),
        Err(err) if err.kind() == std::io::ErrorKind::InvalidData => None,
        Err(err) => return Err(err.into()),
    };
    let Some(plain) = opened else {
        files::set_aside(&waiting.path, &into.inbox(), &waiting.id)?;
        marks::add(into, waiting.id, from.is_some());
        return Ok(());
    };
    let sealed = key.seal(&waiting.id, &plain)?;
    match files::write_new(&into.inbox(), &waiting.id, &sealed) {
        Err(err) if err.kind() != std::io::ErrorKind::AlreadyExists => return Err(err.into()),
        Ok(()) | Err(_) => {},
    }
    wa_vault::fsx::remove_optional(&waiting.path)?;
    Ok(())
}
