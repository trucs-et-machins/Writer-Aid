//! Filing the captures waiting on disk at an unlock (ADR 0030). Each file is opened with the
//! key of the slot it sits in, filed under its own id, and only then deleted. A file that
//! does not open, or does not file, stays where it is and is marked as kept ([`Marks`]).

use wa_domain::Timestamp;
use wa_sync::SyncState;
use wa_vault::{Vault, VaultError, fsx, open_inbox};
use wa_workspace::Workspace;

use super::files::{self, Waiting};
use super::handover;
use super::marks::Marks;
use super::{Payload, check_text};
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::losing_base;
use crate::session::{Inner, Session};
use crate::store::VaultStore;

/// Why a re-key that lost leaves its captures stranded: they open with that generation's key.
pub(crate) const STRANDED: &str = "captures sealed on this device wait for the passphrase used \
     before the re-key: unlock once with it, then with the new one";

/// What happened to one capture file.
enum Outcome {
    /// Filed as a page now.
    Filed,
    /// Its id was already a page: nothing written, the file deleted.
    Known,
    /// Kept on disk: it does not open with the key of its slot.
    Damaged,
    /// Kept on disk for another reason: a later unlock may file it.
    Kept,
}

/// After an unlock: [`file_waiting`], with the filed captures counted in `shared.filed`,
/// which the UI reads after an unlock. The caller holds the session lock.
pub(crate) fn after_unlock(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let filed = file_waiting(inner, paths, now);
    inner.shared.filed = inner.shared.filed.saturating_add(filed);
}

/// Writes the inbox key of the slot in use, files every capture on disk there and in each older
/// slot, and marks those it keeps. Answers how many were filed; none without an open vault.
///
/// In a generation that lost to another re-key nothing is filed, as edits made there may stay
/// behind: the captures move on for the winner instead ([`handover`]).
pub(super) fn file_waiting(inner: &mut Inner, paths: &Paths, now: Timestamp) -> u32 {
    let Session::Unlocked(unlocked) = &mut inner.session else {
        return 0;
    };
    files::refresh_key_logged(paths, unlocked.vault());
    match losing_base(paths) {
        Ok(None) => {},
        Ok(Some(base)) => {
            handover::to_base(unlocked.vault(), paths, &base);
            return 0;
        },
        Err(err) => log::warn!("whether a re-key lost could not be told: {err}"),
    }
    let before = unlocked.workspace.store().pending();
    let current = unlocked.workspace.store().shared();
    let mut filed = 0;
    match files::captures(&paths.inbox()) {
        Ok(found) => {
            let kept = file_all(&mut unlocked.workspace, paths, &current, &found, &mut filed);
            keep(paths, &kept);
        },
        Err(err) => log::warn!("the sealed inbox could not be read: {err}"),
    }
    for older in paths.older() {
        file_older(
            &mut unlocked.workspace,
            (paths, &older),
            &current,
            &mut filed,
        );
    }
    if unlocked.workspace.store().pending() != before {
        inner.sync.last_write = Some(now);
    }
    if filed > 0 {
        log::info!("{filed} sealed captures filed");
    }
    filed
}

/// Marks what a pass kept in `slot`.
fn keep(slot: &Paths, kept: &Marks) {
    if kept.len() > 0 {
        log::info!("{} sealed captures kept on disk", kept.len());
    }
    kept.save(slot);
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
    filed: &mut u32,
) {
    let found = match files::captures(&older.inbox()) {
        Ok(found) if found.is_empty() => return Marks::default().save(older),
        Ok(found) => found,
        Err(err) => return log::warn!("an older inbox could not be read: {err}"),
    };
    let opened = Vault::read_header(&older.vault()).ok().and_then(|header| {
        wa_vault::open_previous(current, &older.vault(), header.vault_id()).ok()
    });
    let kept = if let Some(vault) = opened {
        file_all(workspace, paths, &vault, &found, filed)
    } else {
        log::warn!("captures of an older key stay: no key kept for them here");
        Marks::all_other(&found)
    };
    keep(older, &kept);
}

/// Files each capture of `found`, opened with `vault`, and answers which stay. One under
/// the id of a synced page whose file is missing here stays: only a forged capture has such
/// an id, and filing it would replace that page on every device.
fn file_all(
    workspace: &mut Workspace<VaultStore>,
    paths: &Paths,
    vault: &Vault,
    found: &[Waiting],
    filed: &mut u32,
) -> Marks {
    let mut kept = Marks::default();
    if found.is_empty() {
        return kept;
    }
    let synced = SyncState::load(paths.sync_state());
    for waiting in found {
        let page = format!("pages/{}.wa", waiting.id);
        let known = synced.as_ref().is_ok_and(|state| state.knows(&page));
        if known && !paths.vault().join(&page).is_file() {
            log::warn!("a sealed capture has the id of a synced page missing here; it stays");
            kept.other.insert(waiting.id);
            continue;
        }
        match file_one(workspace, vault, waiting) {
            Outcome::Filed => *filed = filed.saturating_add(1),
            Outcome::Known => {},
            Outcome::Damaged => {
                kept.damaged.insert(waiting.id);
            },
            Outcome::Kept => {
                kept.other.insert(waiting.id);
            },
        }
    }
    kept
}

/// Opens one capture, files it under its own id, then deletes its file.
fn file_one(workspace: &mut Workspace<VaultStore>, vault: &Vault, waiting: &Waiting) -> Outcome {
    let sealed = match files::read_capture(&waiting.path) {
        Ok(sealed) => sealed,
        Err(err) => {
            log::warn!("a sealed capture could not be read; it stays");
            return if err.kind() == std::io::ErrorKind::InvalidData {
                Outcome::Damaged
            } else {
                Outcome::Kept
            };
        },
    };
    let plain = match open_inbox(vault, &waiting.id, &sealed) {
        Ok(plain) => plain,
        Err(err) => {
            log::warn!("a sealed capture does not open with this key; it stays");
            return if matches!(err, VaultError::Damaged) {
                Outcome::Damaged
            } else {
                Outcome::Kept
            };
        },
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
