//! Following a re-key that won over this device's own (ADR 0026): the winner holds no key
//! of the generation here, only of one both came from. What was written here is sealed
//! again under that older key first, into its slot's `local/conflicts/`, so the import
//! after following brings it back as copies.

use wa_vault::{Vault, open_previous};

use super::carry_copy;
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::Inner;
use crate::sync::rekeyed;
use note::Note;

mod note;

/// Why a device cannot follow a rival re-key yet.
pub(super) const UNSAVED: &str = "another device's re-key won over the one made here. Unlock \
     once with the passphrase this device used, so what it wrote is kept, then with the new one";

/// [`stash_lost`] for the open vault, if any, and its long cuts (ADR 0037): after its unlock, before a round refused because
/// it lost, and at its lock. A failure is logged and holds the device back from following
/// ([`stashed`]) until a later try works.
pub(crate) fn stash_open(inner: &mut Inner, paths: &Paths) {
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    if let Err(err) = stash_lost(paths, open.vault()) {
        log::warn!("what this generation wrote could not be set aside yet: {err}");
    }
    crate::cuts::carry::to_base(&open.workspace.store().shared(), paths);
}

/// While `vault`, the one in use, is open and a rival re-key is staged: sets aside every
/// version written in this generation for it, again whenever a file changed since. The [`Note`]
/// lists what is set aside. It leaves out an image that failed, and is not written while the
/// disk refuses a pin or a page, so both are tried again.
///
/// # Errors
/// The disk's, or an older key that does not open.
fn stash_lost(paths: &Paths, vault: &Vault) -> Result<(), AppError> {
    let Some(base) = losing_base(paths)? else {
        return Ok(());
    };
    let active = paths.at(paths.slot());
    let id = Vault::read_header(&base.vault())?.vault_id();
    let files = note::files(&active)?;
    let before = Note::read(&active, id)?;
    if before.as_ref().is_some_and(|note| note.covers(&files)) {
        return Ok(());
    }
    let older = open_previous(vault, &base.vault(), id)?;
    let count = carry_copy(vault, &older, &base, &active)?;
    let done = |name: &str| before.as_ref().is_some_and(|note| note.holds(&files, name));
    let left = super::images::stash(vault, &older, &base.kept(), done)?;
    super::pins::stash((vault, &active.kept()), (&older, &base.kept()))?;
    if !left.is_empty() {
        log::warn!(
            "{} images of a re-key that lost wait to be set aside",
            left.len()
        );
    }
    Note::new(id, files, &left).write(&active)?;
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
/// [`UNSAVED`] while anything written there is not set aside; the disk's.
pub(super) fn stashed(paths: &Paths, active: &Paths) -> Result<Paths, AppError> {
    let base = losing_base(paths)?.ok_or(AppError::Malformed)?;
    let id = Vault::read_header(&base.vault())?.vault_id();
    let files = note::files(active)?;
    if Note::read(active, id)?.is_some_and(|note| note.covers(&files)) {
        return Ok(base);
    }
    Err(AppError::invalid(UNSAVED))
}

/// The newest older slot whose key `winner` holds.
fn base(paths: &Paths, winner: &wa_vault::Header) -> Option<Paths> {
    paths.older().into_iter().find(|older| {
        Vault::read_header(&older.vault())
            .is_ok_and(|header| winner.follows(header.vault_id(), header.key_check()))
    })
}
