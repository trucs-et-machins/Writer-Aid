//! Captures of a generation that lost to another device's re-key (ADR 0026, 0030). The winner
//! cannot open them, so while the losing vault is open each is sealed again for the older
//! generation both came from, under the same id. Following the winner then files them from
//! that older slot, whose key it holds.

use wa_vault::{InboxKey, Vault, Zeroizing, open_inbox, open_previous};

use super::files::{self, Waiting};
use crate::error::AppError;
use crate::paths::Paths;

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
    let id = Vault::read_header(&base.vault())?.vault_id();
    let key = InboxKey::of(&open_previous(losing, &base.vault(), id)?)?;
    let mut stayed = 0_usize;
    for waiting in &found {
        if let Err(err) = move_one(losing, &key, waiting, base) {
            log::warn!("a sealed capture stays in a re-key that lost: {err}");
            stayed = stayed.saturating_add(1);
        }
    }
    Ok(stayed)
}

/// Seals one capture again for `base`, then deletes its file. One that does not open moves
/// as it is, so it is kept and counted there and never stops the device from following.
fn move_one(
    losing: &Vault,
    key: &InboxKey,
    waiting: &Waiting,
    base: &Paths,
) -> Result<(), AppError> {
    let opened: Option<Zeroizing<Vec<u8>>> = match files::read_capture(&waiting.path) {
        Ok(sealed) => open_inbox(losing, &waiting.id, &sealed).ok(),
        Err(err) if err.kind() == std::io::ErrorKind::InvalidData => None,
        Err(err) => return Err(err.into()),
    };
    let Some(plain) = opened else {
        return Ok(files::set_aside(&waiting.path, &base.inbox(), &waiting.id)?);
    };
    let sealed = key.seal(&waiting.id, &plain)?;
    match files::write_new(&base.inbox(), &waiting.id, &sealed) {
        Err(err) if err.kind() != std::io::ErrorKind::AlreadyExists => return Err(err.into()),
        Ok(()) | Err(_) => {},
    }
    wa_vault::fsx::remove_optional(&waiting.path)?;
    Ok(())
}
