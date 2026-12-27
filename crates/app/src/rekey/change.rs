//! A passphrase change without a re-key (A): format 3 only. The new slot replaces and
//! retires every other one, so once synced the old passphrase opens no copy that syncs.

use std::sync::Arc;

use secrecy::SecretString;
use wa_api::{ApiError, ChangePassphrase, KeepOnlyMine, RekeyStatus, RemoteKind};
use wa_vault::{Format, Vault};

use super::status;
use crate::error::AppError;
use crate::session::SessionManager;
use crate::session::vault::strong;
use crate::sync;

/// `vault.change_passphrase`: checks the current passphrase, sets the new one, turns
/// fingerprint unlock off, and syncs the header at once.
///
/// # Errors
/// `BadSecret` for a wrong current passphrase; refused on a format 2 vault (it needs a
/// re-key) or while locked.
pub(crate) fn change_passphrase(
    manager: &SessionManager,
    call: ChangePassphrase,
) -> Result<(), AppError> {
    let new = strong(call.new)?;
    let current = SecretString::from(call.current);
    replace(manager, &current, &new)?;
    log::info!("passphrase changed; every other one is retired");
    Ok(())
}

/// `rekey.keep_only_mine` (WB-38): `current` stays, every other passphrase is retired. Nothing
/// changes when it is the only one.
///
/// It is a change to the same passphrase: the kept one gets a slot of its own making. Only
/// retiring the others would let two devices that each keep their own at once retire each
/// other's slot, and lock the writer out. The strength rule is not asked again. It syncs first,
/// so a passphrase another device retired meanwhile is refused, not kept.
///
/// # Errors
/// As [`change_passphrase`].
pub(crate) fn keep_only_mine(
    manager: &SessionManager,
    call: KeepOnlyMine,
) -> Result<RekeyStatus, AppError> {
    let current = SecretString::from(call.current);
    if manager.lock().remote.kind != RemoteKind::None {
        sync::sync_now(manager);
    }
    if status(manager).passphrases == 1 {
        Vault::unlock(&manager.paths.vault(), &current)?;
        return Ok(status(manager));
    }
    replace(manager, &current, &current)?;
    log::info!("one passphrase kept; every other one is retired");
    Ok(status(manager))
}

/// Puts `new` in place of every passphrase of the open vault, which `current` must open, turns
/// fingerprint unlock off and syncs the header.
fn replace(
    manager: &SessionManager,
    current: &SecretString,
    new: &SecretString,
) -> Result<(), AppError> {
    let paths = &manager.paths;
    if paths.active() != Format::V3 {
        return Err(AppError::invalid(
            "this vault needs a re-key before its passphrase can be changed for good",
        ));
    }
    let rounds = manager.rounds();
    let kdf = manager.fence.kdf()?;
    {
        let mut inner = manager.lock();
        let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
        let mut vault = Vault::unlock(&paths.vault(), current)?;
        vault.change_passphrase(new, kdf)?;
        open.workspace.store_mut().use_vault(Arc::new(vault));
    }
    crate::biometric::remove(paths)?;
    if manager.lock().remote.kind != RemoteKind::None {
        sync::round(manager, &rounds);
    }
    Ok(())
}
