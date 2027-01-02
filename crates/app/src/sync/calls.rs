//! Calls that configure the remote: folder, disconnect, and what both share.
//!
//! The remote is only replaced under the round lock. Its sync base is dropped unless the
//! location is proven to be the same one: a base recorded elsewhere could make an older
//! version look newer. Nothing is saved before the remote passed its checks.

use std::path::PathBuf;
use std::sync::MutexGuard;

use wa_api::{ApiError, MoveCheck, RemoteKind, SyncPhase, SyncStatus};
use wa_sync::{Http, Remote, SyncError, UreqHttp};
use wa_vault::fsx;

use super::join::{self, check_remote};
use super::round::round;
use super::token::{self, SignIn};
use super::{RemoteConfig, SyncInfo, attach_token, nextcloud, open_remote, sync_reply};
use crate::attachments::queue;
use crate::error::AppError;
use crate::files;
use crate::phone;
use crate::session::{Session, SessionManager, outside_path};

/// `sync.connect_folder`: checks the folder, makes it the remote, syncs once. On a phone the
/// folder follows the rules of `phone/places.rs` and needs "All files access".
pub(crate) fn connect_folder(manager: &SessionManager, path: &str) -> Result<SyncStatus, AppError> {
    let phone = manager.phone.get();
    let folder = match phone {
        Some(ask) => phone::sync_folder(manager, ask, path)?,
        None => existing_folder(manager, path)?,
    };
    let config = RemoteConfig {
        kind: RemoteKind::Folder,
        folder: Some(folder),
        ..RemoteConfig::default()
    };
    let remote = open_remote(phone, &config, None)?;
    adopt_during(manager, &manager.rounds(), (config, None), remote)
}

/// A computer's sync folder: any folder that exists outside the app's data.
fn existing_folder(manager: &SessionManager, path: &str) -> Result<PathBuf, AppError> {
    let folder = outside_path(manager, path)?;
    if !folder.is_dir() {
        return Err(AppError::invalid(
            "that folder does not exist or its drive is not connected",
        ));
    }
    Ok(folder)
}

/// [`adopt_during`] with its own round lock.
#[cfg(test)]
pub(crate) fn adopt(
    manager: &SessionManager,
    config: RemoteConfig,
    token: Option<wa_sync::dropbox::RefreshToken>,
    remote: Box<dyn Remote + Send>,
) -> Result<SyncStatus, AppError> {
    let sign_in = token.map(SignIn::Dropbox);
    adopt_during(manager, &manager.rounds(), (config, sign_in), remote)
}

/// Checks an authenticated `remote`, makes it this device's remote and syncs once. The
/// caller already holds the round lock `rounds`.
///
/// An empty remote is taken for a first upload, but not where this device already synced:
/// there its vault went missing, and only disconnecting first makes it a fresh start.
pub(super) fn adopt_during(
    manager: &SessionManager,
    rounds: &MutexGuard<'_, ()>,
    (mut config, token): (RemoteConfig, Option<SignIn>),
    mut remote: Box<dyn Remote + Send>,
) -> Result<SyncStatus, AppError> {
    let held = check_remote(&mut *remote, &manager.paths, manager.fence)
        .map_err(|err| join::phone_words(manager, err))?;
    let old = manager.lock().remote.clone();
    let named = !config.kind.is_webdav() || old.location == config.location;
    let same_place = old.kind == config.kind
        && old.folder == config.folder
        && old.app_key == config.app_key
        && named;
    config.fresh = !held;
    if same_place && !held && !old.fresh {
        return Err(SyncError::Vanished.into());
    }
    let phone_folder = config.kind == RemoteKind::Folder && manager.phone.get().is_some();
    if phone_folder && !held && !same_place {
        join::refuse_partial(&mut *remote, &manager.paths)?;
    }
    join::mark(&manager.paths)?;
    let proven = same_place && config.location.is_some() && old.location == config.location;
    switch(manager, (config, proven), token, remote)?;
    log::info!("sync connected");
    Ok(round(manager, rounds))
}

/// `sync.unreadable_versions`: how many vault files and versions set aside could not be read.
pub(crate) fn unreadable_versions(manager: &SessionManager) -> Result<u32, AppError> {
    match &manager.lock().session {
        Session::Unlocked(open) => Ok(open.unreadable_files()),
        Session::Locked => Err(ApiError::Locked.into()),
        Session::NoVault => Err(ApiError::NoVault.into()),
    }
}

/// Forgets the pictures waiting for a round, which stay in the vault: another device's map may
/// still name one, and with sync off no round would show it before the purge (ADR 0027).
fn forget_purges(manager: &SessionManager) -> Result<(), AppError> {
    fsx::remove_optional(&manager.paths.local().join(queue::FILE))?;
    if let Some(open) = manager.lock().session.unlocked_mut() {
        open.purges.forget();
    }
    Ok(())
}

/// `sync.disconnect`: stops syncing and forgets the remote and its credentials. Vault files
/// stay, even those of an unfinished join.
pub(crate) fn disconnect(manager: &SessionManager) -> Result<SyncStatus, AppError> {
    disconnect_with(manager, &mut UreqHttp::new())
}

/// [`disconnect`] over any HTTP client. An app password the server made for this device alone
/// is withdrawn there.
pub(crate) fn disconnect_with(
    manager: &SessionManager,
    http: &mut dyn Http,
) -> Result<SyncStatus, AppError> {
    let _rounds = manager.rounds();
    forget_purges(manager)?;
    let used = manager.lock().token.take();
    forget_remote(manager, RemoteConfig::default(), false)?;
    log::info!("sync disconnected");
    if let Some(SignIn::WebDav(dav)) = used.filter(SignIn::is_ours_alone) {
        nextcloud::withdrawn(http, &dav.account);
    }
    Ok(sync_reply(manager))
}

/// `sync.prepare_move`: a last full round with the present place, and what it left behind.
pub(crate) fn prepare_move(manager: &SessionManager) -> MoveCheck {
    let status = round(manager, &manager.rounds());
    MoveCheck {
        reached: status.phase == SyncPhase::Idle && status.remote != RemoteKind::None,
        left: manager.lock().sync.left.max(status.pending),
    }
}

/// Makes `config` the remote, with its token and an already opened `remote`. The sync base
/// is kept only if the location is `proven` to be the one it was recorded against.
fn switch(
    manager: &SessionManager,
    (config, proven): (RemoteConfig, bool),
    token: Option<SignIn>,
    remote: Box<dyn Remote + Send>,
) -> Result<(), AppError> {
    forget_remote(manager, config, proven)?;
    let mut guard = manager.lock();
    let inner = &mut *guard;
    inner.token = token;
    inner.live = Some(remote);
    attach_token(manager, inner);
    Ok(())
}

/// Saves `config` and drops everything that belonged to the previous remote, a sign-in
/// under way included. The base goes first, so it never outlives its config.
fn forget_remote(
    manager: &SessionManager,
    config: RemoteConfig,
    keep_base: bool,
) -> Result<(), AppError> {
    let mut guard = manager.lock();
    let inner = &mut *guard;
    if !keep_base {
        fsx::remove_optional(&manager.paths.sync_state())?;
        fsx::remove_optional(&wa_sync::blob_cache_path(manager.paths.sync_state()))?;
    }
    token::forget(&manager.paths)?;
    files::write_json(&manager.paths.remote(), &config)?;
    inner.remote = config;
    inner.sync = SyncInfo {
        pending_locked: inner.sync.pending_locked,
        ..SyncInfo::default()
    };
    inner.login = None;
    inner.nextcloud = None;
    inner.token = None;
    inner.token_sealed = false;
    inner.live = None;
    Ok(())
}
