//! Running a re-key: start, resume after a crash or a lost connection, or cancel.
//!
//! The round lock is held throughout, so no sync round runs meanwhile; the session lock is
//! taken only briefly, never across a network call.

use std::sync::{Arc, MutexGuard};

use secrecy::SecretString;
use wa_api::{RekeyStatus, RemoteKind, ResumeRekey, StartRekey};
use wa_vault::{Format, Vault, fsx};

use super::journal::{self, Journal};
use super::{Progress, place, stage, status};
use crate::attachments::queue;
use crate::error::AppError;
use crate::paths::Slot;
use crate::sealed;
use crate::session::follow::STALE;
use crate::session::vault::{replace_open, strong};
use crate::session::{SessionManager, emit_session, rescue};
use crate::sync::{self, rekeyed};

/// `rekey.start`: checks the current passphrase, sends what waits, stages the new vault and
/// runs it to the end.
///
/// # Errors
/// `BadSecret` for a wrong current passphrase; refused while another re-key waits to be
/// followed or resumed, or when the last writes cannot be sent.
pub(crate) fn start(manager: &SessionManager, call: StartRekey) -> Result<RekeyStatus, AppError> {
    let since = manager.lock().locks;
    let new = strong(call.new)?;
    let current = SecretString::from(call.current);
    let paths = &manager.paths;
    let rounds = manager.rounds();
    if journal::load(paths).is_some() {
        return Err(AppError::invalid(
            "a re-key is under way: resume or cancel it",
        ));
    }
    if rekeyed::staged(paths).is_some() {
        return Err(AppError::invalid(place::LOST));
    }
    let old = Arc::new(Vault::unlock(&paths.vault(), &current)?);
    if let Some(open) = manager.lock().session.unlocked_mut() {
        rescue::all(open)?;
    }
    send_first(manager, &rounds)?;
    let journal = stage::make(manager, &old, &new)?;
    journal::save(paths, &journal)?;
    log::info!("re-key staged: {} files to send", journal.total);
    finish(manager, &old, &new, since)
}

/// `rekey.resume`: the new passphrase opens the stage, and the re-key goes on.
///
/// # Errors
/// `BadSecret` for another passphrase; as [`start`] otherwise.
pub(crate) fn resume(manager: &SessionManager, call: ResumeRekey) -> Result<RekeyStatus, AppError> {
    let since = manager.lock().locks;
    let new = SecretString::from(call.new);
    let _rounds = manager.rounds();
    let Some(journal) = journal::load(&manager.paths) else {
        return Err(AppError::invalid("there is no re-key to resume"));
    };
    if journal.words && journal::in_use(&manager.paths, &journal) {
        return Ok(status(manager));
    }
    if !journal.words {
        Vault::unlock(&journal::stage(&manager.paths), &new)?;
    }
    let old = {
        let mut inner = manager.lock();
        let open = inner
            .session
            .unlocked_mut()
            .ok_or(wa_api::ApiError::Locked)?;
        open.workspace.store().shared()
    };
    if journal.words {
        return activate(manager, &old, &new, (journal, since));
    }
    finish(manager, &old, &new, since)
}

/// `rekey.cancel`: before the new vault is in use, drops the stage; nothing else changed.
///
/// # Errors
/// Refused once the new vault is in use.
pub(crate) fn cancel(manager: &SessionManager) -> Result<RekeyStatus, AppError> {
    let _rounds = manager.rounds();
    let paths = &manager.paths;
    let journal = journal::load(paths);
    if journal.as_ref().is_some_and(|journal| journal.words) {
        return Err(AppError::invalid(
            "the re-key is done: confirm the new words",
        ));
    }
    if journal.is_some_and(|journal| journal.switching) && switched_there(manager)? {
        return Err(AppError::invalid(SWITCHED));
    }
    journal::drop_stage(paths)?;
    journal::remove(paths)?;
    manager.lock().rekey = Progress::default();
    log::info!("re-key cancelled");
    Ok(status(manager))
}

/// Why a re-key that switched cannot be cancelled.
const SWITCHED: &str = "the sync place already holds the re-keyed vault, so every device \
     will need the new passphrase: resume to finish and get the new recovery words";

/// Whether the place names the staged vault; unknown (offline) counts as yes.
fn switched_there(manager: &SessionManager) -> Result<bool, AppError> {
    let Some(mut remote) = take_remote(manager)? else {
        return Ok(false);
    };
    let found = place::switched(&mut *remote, &journal::stage(&manager.paths));
    manager.lock().live = Some(remote);
    Ok(found.unwrap_or(true))
}

/// Sends the stage and switches (with a remote), then takes the new vault into use.
fn finish(
    manager: &SessionManager,
    old: &Arc<Vault>,
    new: &SecretString,
    since: u64,
) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let mut journal = journal::load(paths).ok_or(AppError::Malformed)?;
    let stage = journal::stage(paths);
    manager.lock().rekey = Progress {
        done: 0,
        total: journal.total,
        problem: None,
    };
    if let Some(mut remote) = take_remote(manager)? {
        let old_header = Vault::read_header(old.dir())?;
        let sent = place::publish(manager, &mut *remote, &mut journal, (&stage, &old_header))
            .and_then(|()| match old_header.format() {
                Format::V2 => place::keep_stub(&mut *remote, &old_header).map(|_wrote| ()),
                Format::V3 => Ok(()),
            });
        manager.lock().live = Some(remote);
        if let Err(err) = sent {
            if err.to_string().contains(place::LOST) {
                journal::drop_stage(paths)?;
                journal::remove(paths)?;
            }
            manager.lock().rekey.problem = Some(problem(&err));
            return Err(err);
        }
    }
    activate(manager, old, new, (journal, since))
}

/// Moves the stage to the new slot (`v3/vault/` from format 2, `v3/<id>/vault/` from
/// format 3), carries the Dropbox sign-in, and opens the new vault. The journal says first
/// that the place switched, so a crash here resumes here. `since` counts the locks before the
/// re-key: after a later one the new vault is in use but not open.
fn activate(
    manager: &SessionManager,
    old: &Vault,
    new: &SecretString,
    (mut journal, since): (Journal, u64),
) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let from = paths.at(paths.slot());
    let to = match from.slot() {
        Slot::V2 => paths.of(Format::V3),
        Slot::V3 | Slot::Later(_) => paths.at(Slot::Later(journal.vault_id)),
    };
    journal.words = true;
    journal::save(paths, &journal)?;
    let target = to.vault();
    if journal::stage(paths).is_dir() {
        if target.exists() {
            std::fs::remove_dir_all(&target)?;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(journal::stage(paths), &target)?;
    }
    let vault = Vault::unlock(&target, new)?;
    sync::carry_sign_in(old, &vault, &from, &to)?;
    crate::biometric::remove(&from)?;
    let stale = serde_json::to_vec(&old.vault_id()).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&to.local().join(STALE), &stale)?;
    {
        let _nothing_sealed_meanwhile = manager.lock();
        queue::carry(&from, &to);
        paths.activate(&to.slot())?;
        sealed::files::refresh_key_logged(&to, &vault);
    }
    log::info!("re-key done: this device uses the new vault");
    replace_open(manager, Arc::new(vault), since)?;
    emit_session(manager);
    Ok(status(manager))
}

/// The remote this device syncs with, if any, taken for the re-key.
fn take_remote(
    manager: &SessionManager,
) -> Result<Option<Box<dyn wa_sync::Remote + Send>>, AppError> {
    let mut inner = manager.lock();
    if inner.remote.kind == RemoteKind::None {
        return Ok(None);
    }
    match inner.live.take() {
        Some(remote) => Ok(Some(remote)),
        None => {
            sync::open_remote(manager.phone.get(), &inner.remote, inner.token.as_ref()).map(Some)
        },
    }
}

/// Sends what waits and takes in what the others sent. A round can itself leave a write (a
/// picture purged once everything arrived), so a second one sends that. A file left for later,
/// damaged, refused or of a newer app does not stop the re-key: the stage is a whole copy of
/// this device's folder and goes to a folder of its own, and what only another device holds
/// comes over when that one follows.
///
/// # Errors
/// Refused while a round fails, as without the place.
fn send_first(manager: &SessionManager, rounds: &MutexGuard<'_, ()>) -> Result<(), AppError> {
    if manager.lock().remote.kind == RemoteKind::None {
        return Ok(());
    }
    let waiting = || sync::writes_waiting(&mut manager.lock());
    let mut status = sync::round(manager, rounds);
    if status.phase == wa_api::SyncPhase::Idle && waiting() > 0 {
        status = sync::round(manager, rounds);
    }
    if status.phase != wa_api::SyncPhase::Idle {
        return Err(AppError::invalid(
            "your last changes could not be sent yet. Connect, let sync finish, then start again",
        ));
    }
    Ok(())
}

/// What the writer reads when a re-key stops: never a path or a passphrase.
fn problem(err: &AppError) -> String {
    match err {
        AppError::Api(_) => err.to_string(),
        AppError::Sync(sync) => crate::error::sync_reason(sync).to_owned(),
        AppError::Vault(_) | AppError::Io(_) | AppError::Malformed => {
            "the re-key stopped before the end: resume it".to_owned()
        },
    }
}
