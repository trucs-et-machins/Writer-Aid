//! Opening the place `remote.json` names, with the sign-in this device keeps for it.

use wa_api::{RemoteKind, SyncPhase, SyncProblem};
use wa_sync::dropbox::DropboxRemote;
use wa_sync::{FolderRemote, Http, Remote, UreqHttp};

use super::RemoteConfig;
use super::token::{self, SignIn};
use crate::error::AppError;
use crate::phone::{self, AskPhone};
use crate::session::{Inner, SessionManager};

/// Why a Dropbox remote without a token cannot sync.
const RECONNECT: &str = "Dropbox needs to be connected again";

/// Why a place without a sign-in cannot sync.
pub(super) const fn reconnect(kind: RemoteKind) -> &'static str {
    match kind {
        RemoteKind::Nextcloud => "Nextcloud needs to be connected again",
        RemoteKind::Koofr => "Koofr needs to be connected again",
        RemoteKind::WebDav => "the WebDAV service needs to be connected again",
        RemoteKind::Dropbox | RemoteKind::None | RemoteKind::Folder => RECONNECT,
    }
}

/// While unlocked with a place that needs a sign-in: seals a fresh one, or opens the sealed
/// one. With neither, the status says at once that it must be connected again.
pub(crate) fn attach_token(manager: &SessionManager, inner: &mut Inner) {
    let kind = inner.remote.kind;
    if kind != RemoteKind::Dropbox && !kind.is_webdav() {
        return;
    }
    let Some(unlocked) = inner.session.unlocked_mut() else {
        return;
    };
    let vault = unlocked.vault();
    if let Some(token) = &inner.token {
        if !inner.token_sealed {
            match token::seal(vault, &manager.paths, token) {
                Ok(()) => inner.token_sealed = true,
                Err(err) => log::warn!("the sign-in could not be sealed: {err}"),
            }
        }
        return;
    }
    match token::open(vault, &manager.paths, kind) {
        Ok(found) => {
            inner.token_sealed = found.is_some();
            inner.token = found;
        },
        Err(err) => log::warn!("the sealed sign-in could not be opened: {err}"),
    }
    if inner.token.is_none() {
        inner.sync.phase = SyncPhase::Error(reconnect(kind).to_owned());
        inner.sync.problem = kind.is_webdav().then_some(SyncProblem::SignIn);
    }
}

/// Opens the remote `config` describes. On a phone a folder is opened behind its access
/// check. Nothing is asked of the phone here, so the session lock may be held.
pub(crate) fn open_remote(
    phone: Option<&AskPhone>,
    config: &RemoteConfig,
    token: Option<&SignIn>,
) -> Result<Box<dyn Remote + Send>, AppError> {
    match (phone, &config.folder) {
        (Some(ask), Some(folder)) if config.kind == RemoteKind::Folder => {
            Ok(Box::new(phone::gated(ask, folder.clone())))
        },
        _ => open_remote_with(config, token, UreqHttp::new()),
    }
}

/// [`open_remote`] over any HTTP client. Dropbox always uses the App key stored with the
/// connection: its token belongs to that app.
pub(crate) fn open_remote_with<H: Http + Send + 'static>(
    config: &RemoteConfig,
    token: Option<&SignIn>,
    http: H,
) -> Result<Box<dyn Remote + Send>, AppError> {
    match config.kind {
        RemoteKind::None => Err(AppError::invalid("no remote is configured")),
        RemoteKind::Folder => {
            let unset = || AppError::invalid("the sync folder is not set");
            let folder = config.folder.clone().ok_or_else(unset)?;
            Ok(Box::new(FolderRemote::new(folder)))
        },
        RemoteKind::Dropbox => {
            let (Some(app_key), Some(SignIn::Dropbox(token))) = (&config.app_key, token) else {
                return Err(AppError::invalid(RECONNECT));
            };
            let remote = DropboxRemote::new(http, app_key, token::copy(token));
            Ok(Box::new(remote))
        },
        RemoteKind::Nextcloud | RemoteKind::Koofr | RemoteKind::WebDav => {
            let Some(SignIn::WebDav(dav)) = token else {
                return Err(AppError::invalid(reconnect(config.kind)));
            };
            Ok(Box::new(dav.remote(http)))
        },
    }
}
