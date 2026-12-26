//! Following a re-key that won over this device's own (ADR 0026): the winner holds no key
//! of the generation here, only of one both came from. What was written here is sealed
//! again under that older key first, into its slot's `local/conflicts/`, so the import
//! after following brings it back as copies.

use wa_vault::{Vault, fsx, open_previous};

use super::carry_copy;
use crate::error::AppError;
use crate::paths::{Paths, lost_note};
use crate::sync::rekeyed;

/// Why a device cannot follow a rival re-key yet.
pub(super) const UNSAVED: &str = "another device's re-key won over the one made here. Unlock \
     once with the passphrase this device used, so what it wrote is kept, then with the new one";

/// While the vault in use is open and a rival re-key is staged: sets aside every version
/// written in this generation for it, once. A disk that refuses a pin leaves the [`lost_note`]
/// unwritten, so this runs again: the losing folder is not read once the device followed.
///
/// # Errors
/// The disk's, or an older key that does not open.
pub(crate) fn stash_lost(paths: &Paths, vault: &Vault) -> Result<(), AppError> {
    let active = paths.at(paths.slot());
    let note = lost_note(&active);
    if note.is_file() {
        return Ok(());
    }
    let Some(base) = losing_base(paths)? else {
        return Ok(());
    };
    let id = Vault::read_header(&base.vault())?.vault_id();
    let older = open_previous(vault, &base.vault(), id)?;
    let count = carry_copy(vault, &older, &base, &active)?;
    let images = super::images::stash(vault, &older, &base.kept());
    if images > 0 {
        log::warn!("{images} images of a re-key that lost could not be set aside");
    }
    super::pins::stash((vault, &active.kept()), (&older, &base.kept()))?;
    let bytes = serde_json::to_vec(&id).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&note, &bytes)?;
    log::info!("{count} versions of a re-key that lost are set aside for the winner");
    Ok(())
}

/// While a re-key that won over the one in use is staged: the older slot whose key the
/// winner holds, where what this generation wrote is set aside.
///
/// # Errors
/// The header in use cannot be read.
pub(crate) fn losing_base(paths: &Paths) -> Result<Option<Paths>, AppError> {
    let Some((_slot, winner)) = rekeyed::staged(paths) else {
        return Ok(None);
    };
    let ours = Vault::read_header(&paths.at(paths.slot()).vault())?;
    if !rekeyed::rival(&ours, &winner) {
        return Ok(None);
    }
    Ok(base(paths, &winner))
}

/// The slot that [`stash_lost`] filled for the losing slot `active`.
///
/// # Errors
/// [`UNSAVED`] before it ran.
pub(super) fn stashed(paths: &Paths, active: &Paths) -> Result<Paths, AppError> {
    let bytes = fsx::read_optional(&lost_note(active))?;
    let bytes = bytes.ok_or_else(|| AppError::invalid(UNSAVED))?;
    let id = serde_json::from_slice(&bytes).map_err(|_err| AppError::Malformed)?;
    paths.holding(id).ok_or(AppError::Malformed)
}

/// The newest older slot whose key `winner` holds.
fn base(paths: &Paths, winner: &wa_vault::Header) -> Option<Paths> {
    paths.older().into_iter().find(|older| {
        Vault::read_header(&older.vault())
            .is_ok_and(|header| winner.follows(header.vault_id(), header.key_check()))
    })
}
