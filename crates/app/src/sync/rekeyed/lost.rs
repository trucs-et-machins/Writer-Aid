//! A generation that lost to another re-key (ADR 0026): two offline re-keys can both
//! switch in their own copy of a synced folder. The one the folder kept wins; a device on
//! the other syncs only its own `v3/<id>/`, so before every round it reads the chain from
//! `v3/vault.json` too, and stops when that no longer reaches its vault.

use wa_vault::{Format, HEADER_FILE, Header, Vault, fsx};

use super::chain::walk;
use super::local_header;
use crate::error::AppError;
use crate::paths::{Paths, Slot, lost_note};
use crate::sync::guard::Held;

/// Whether this device's generation lost: the place's chain ends on another vault and never
/// passes this one. If that winner holds the key of an older generation kept here, it is
/// staged in its slot, to follow once its passphrase proves it, even if it lost before. Nothing in the place changes.
/// A generation the place holds after all forgets that it lost, so what it writes from now
/// on is set aside again if it loses again.
///
/// # Errors
/// The remote's or the disk's.
fn outrun(paths: &Paths, remote: &mut dyn wa_sync::Remote) -> Result<bool, AppError> {
    if paths.active() != Format::V3 || !Vault::exists(&paths.vault()) {
        return Ok(false);
    }
    let ours = local_header(paths)?;
    let (moved, found) = walk(remote, None)?;
    let Some((bytes, theirs, nested)) = found else {
        return Ok(false);
    };
    if theirs.vault_id() == ours.vault_id() || moved.contains(&ours.vault_id()) {
        fsx::remove_optional(&lost_note(&paths.at(paths.slot())))?;
        return Ok(false);
    }
    let base = paths.older().into_iter().any(|older| {
        Vault::read_header(&older.vault())
            .is_ok_and(|old| theirs.follows(old.vault_id(), old.key_check()))
    });
    let moving = crate::rekey::pending(paths) == Some(theirs.vault_id());
    if nested && base && !moving && theirs.profile() == ours.profile() {
        let slot = paths.at(Slot::Later(theirs.vault_id()));
        fsx::remove_optional(&lost_note(&slot))?;
        let staged = slot.vault().join(HEADER_FILE);
        if fsx::read_optional(&staged)?.as_deref() != Some(bytes.as_slice()) {
            fsx::write_atomic(&staged, &bytes)?;
        }
    }
    log::warn!("another re-key won in the sync place: this generation stops syncing");
    Ok(true)
}

/// Before a round: refuses it if this generation lost ([`outrun`]), after setting aside
/// what it wrote while the vault is open.
///
/// # Errors
/// [`crate::rekey::LOST`], and the remote's or the disk's.
pub(crate) fn stop_if_lost(
    paths: &Paths,
    remote: &mut dyn wa_sync::Remote,
    held: &Held<'_>,
) -> Result<(), AppError> {
    if !outrun(paths, remote)? {
        return Ok(());
    }
    stash(paths, held);
    Err(AppError::invalid(crate::rekey::LOST))
}

/// After [`outrun`], while the vault is open: what it wrote is set aside for the winner.
fn stash(paths: &Paths, held: &Held<'_>) {
    let mut slot = held.borrow_mut();
    let Some(open) = slot.as_mut().and_then(|inner| inner.session.unlocked_mut()) else {
        return;
    };
    if let Err(err) = crate::session::follow::stash_lost(paths, open.vault()) {
        log::warn!("what this generation wrote could not be set aside yet: {err}");
    }
}

/// Whether the staged `winner` follows another line than the vault `ours`: it holds no key
/// of it, so following it needs what was written here set aside first.
pub(crate) fn rival(ours: &Header, winner: &Header) -> bool {
    !winner.follows(ours.vault_id(), ours.key_check())
}
