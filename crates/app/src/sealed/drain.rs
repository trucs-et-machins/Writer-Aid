//! Filing the captures waiting on disk at an unlock (ADR 0030). Each file is opened with the
//! key of the slot it sits in, filed under its own id, and only then deleted. A file that
//! does not open, or does not file, stays where it is and counts as unreadable.

use wa_domain::Timestamp;
use wa_sync::SyncState;
use wa_vault::{Vault, fsx, open_inbox};
use wa_workspace::Workspace;

use super::files::{self, Waiting};
use super::handover;
use super::{Payload, check_text};
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::losing_base;
use crate::session::{Inner, Session};
use crate::store::VaultStore;

/// Why a re-key that lost leaves its captures stranded: they open with that generation's key.
pub(crate) const STRANDED: &str = "captures sealed on this device wait for the passphrase used \
     before the re-key: unlock once with it, then with the new one";

/// What one unlock's pass over the inbox did.
#[derive(Default)]
struct Counts {
    /// Captures filed as pages now.
    filed: u32,
    /// Captures kept on disk: damaged, unfiled, or from a key that does not open them.
    unreadable: u32,
}

/// What happened to one capture file.
enum Outcome {
    /// Filed as a page now.
    Filed,
    /// Its id was already a page: nothing written, the file deleted.
    Known,
    /// Kept on disk.
    Kept,
}

/// After an unlock: writes the inbox key of the slot in use, files every capture waiting in
/// it and in each older slot, and records the counts. Filed captures count in
/// `shared.filed`, which the UI reads after an unlock. The caller holds the session lock.
///
/// In a generation that lost to another re-key nothing is filed, as edits made there may stay
/// behind: the captures move on for the winner instead ([`handover`]).
pub(crate) fn after_unlock(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let Session::Unlocked(unlocked) = &mut inner.session else {
        return;
    };
    files::refresh_key_logged(paths, unlocked.vault());
    match losing_base(paths) {
        Ok(None) => {},
        Ok(Some(base)) => {
            handover::to_base(unlocked.vault(), paths, &base);
            inner.sealed_unreadable = 0;
            return;
        },
        Err(err) => log::warn!("whether a re-key lost could not be told: {err}"),
    }
    let before = unlocked.workspace.store().pending();
    let current = unlocked.workspace.store().shared();
    let mut counts = Counts::default();
    match files::captures(&paths.inbox()) {
        Ok(found) => file_all(
            &mut unlocked.workspace,
            paths,
            &current,
            &found,
            &mut counts,
        ),
        Err(err) => log::warn!("the sealed inbox could not be read: {err}"),
    }
    for older in paths.older() {
        file_older(
            &mut unlocked.workspace,
            (paths, &older),
            &current,
            &mut counts,
        );
    }
    if unlocked.workspace.store().pending() != before {
        inner.sync.last_write = Some(now);
    }
    inner.sealed_unreadable = counts.unreadable;
    inner.shared.filed = inner.shared.filed.saturating_add(counts.filed);
    if counts.filed > 0 || counts.unreadable > 0 {
        log::info!(
            "sealed captures: {} filed, {} kept on disk",
            counts.filed,
            counts.unreadable
        );
    }
}

/// Refuses while captures wait in the slot in use, which a re-key that lost leaves behind
/// once the winner is followed: they open only with the key of that slot.
///
/// # Errors
/// [`STRANDED`] if any capture waits there; the disk's errors.
pub(crate) fn refuse_stranded(paths: &Paths) -> Result<(), AppError> {
    if files::captures(&paths.inbox())?.is_empty() {
        return Ok(());
    }
    Err(AppError::invalid(STRANDED))
}

/// Files the captures of one older slot, opened with the key that slot keeps; all of them
/// stay if that key is not kept here.
fn file_older(
    workspace: &mut Workspace<VaultStore>,
    (paths, older): (&Paths, &Paths),
    current: &Vault,
    counts: &mut Counts,
) {
    let found = match files::captures(&older.inbox()) {
        Ok(found) if found.is_empty() => return,
        Ok(found) => found,
        Err(err) => return log::warn!("an older inbox could not be read: {err}"),
    };
    let opened = Vault::read_header(&older.vault()).ok().and_then(|header| {
        wa_vault::open_previous(current, &older.vault(), header.vault_id()).ok()
    });
    if let Some(vault) = opened {
        file_all(workspace, paths, &vault, &found, counts);
    } else {
        log::warn!("captures of an older key stay: no key kept for them here");
        counts.unreadable = counts
            .unreadable
            .saturating_add(u32::try_from(found.len()).unwrap_or(u32::MAX));
    }
}

/// Files each capture of `found`, opened with `vault`, and counts what happened. One under
/// the id of a synced page whose file is missing here stays: only a forged capture has such
/// an id, and filing it would replace that page on every device.
fn file_all(
    workspace: &mut Workspace<VaultStore>,
    paths: &Paths,
    vault: &Vault,
    found: &[Waiting],
    counts: &mut Counts,
) {
    if found.is_empty() {
        return;
    }
    let synced = SyncState::load(paths.sync_state());
    for waiting in found {
        let page = format!("pages/{}.wa", waiting.id);
        let known = synced.as_ref().is_ok_and(|state| state.knows(&page));
        if known && !paths.vault().join(&page).is_file() {
            log::warn!("a sealed capture has the id of a synced page missing here; it stays");
            counts.unreadable = counts.unreadable.saturating_add(1);
            continue;
        }
        match file_one(workspace, vault, waiting) {
            Outcome::Filed => counts.filed = counts.filed.saturating_add(1),
            Outcome::Known => {},
            Outcome::Kept => counts.unreadable = counts.unreadable.saturating_add(1),
        }
    }
}

/// Opens one capture, files it under its own id, then deletes its file.
fn file_one(workspace: &mut Workspace<VaultStore>, vault: &Vault, waiting: &Waiting) -> Outcome {
    let Ok(sealed) = files::read_capture(&waiting.path) else {
        log::warn!("a sealed capture could not be read; it stays");
        return Outcome::Kept;
    };
    let Ok(plain) = open_inbox(vault, &waiting.id, &sealed) else {
        log::warn!("a sealed capture does not open with this key; it stays");
        return Outcome::Kept;
    };
    let Ok(mut payload) = serde_json::from_slice::<Payload>(plain.as_slice()) else {
        log::warn!("a sealed capture holds nothing readable; it stays");
        return Outcome::Kept;
    };
    if check_text(&payload.text).is_err() {
        log::warn!("a sealed capture holds no usable text; it stays");
        return Outcome::Kept;
    }
    let filed = workspace.file_sealed(
        waiting.id,
        core::mem::take(&mut payload.text),
        Timestamp::from_millis(payload.at),
    );
    let Ok(new) = filed else {
        log::warn!("a sealed capture could not be filed; it stays");
        return Outcome::Kept;
    };
    if let Err(err) = fsx::remove_optional(&waiting.path) {
        log::warn!("a filed capture's file could not be deleted yet: {err}");
    }
    if new { Outcome::Filed } else { Outcome::Known }
}
