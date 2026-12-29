//! Connecting a WebDAV place: Nextcloud, Koofr or another service (ADR 0041).

use wa_api::{ApiError, ConnectWebDav, RemoteKind, SyncStatus};
use wa_domain::DeviceId;
use wa_sync::webdav::{Account, Address, WebDavRemote, check};
use wa_sync::{Http, UreqHttp, content_hash};
use zeroize::Zeroizing;

use super::RemoteConfig;
use super::calls::adopt_during;
use super::token::{DavSignIn, SignIn};
use crate::error::AppError;
use crate::session::{Session, SessionManager};

/// `sync.connect_webdav`: tests the service, makes it the remote, syncs once.
pub(super) fn connect(
    manager: &SessionManager,
    call: ConnectWebDav,
) -> Result<SyncStatus, AppError> {
    connect_with(manager, call, UreqHttp::new)
}

/// [`connect`] over the HTTP clients `http` makes.
pub(crate) fn connect_with<H: Http + Send + 'static>(
    manager: &SessionManager,
    call: ConnectWebDav,
    http: impl Fn() -> H,
) -> Result<SyncStatus, AppError> {
    let password = Zeroizing::new(call.password);
    let address = match call.service {
        RemoteKind::Nextcloud => Address::nextcloud(&call.address)?.nextcloud_files(),
        RemoteKind::Koofr => Address::koofr()?,
        RemoteKind::WebDav => Address::webdav(&call.address)?,
        RemoteKind::None | RemoteKind::Folder | RemoteKind::Dropbox => {
            return Err(AppError::invalid("that is not a WebDAV service"));
        },
    };
    let account = Account::new(address, &call.user, &password)?;
    refuse_locked(manager)?;
    connect_account(manager, call.service, (account, false), http, || Ok(()))
}

/// While a vault is locked its sign-in could not be sealed.
pub(super) fn refuse_locked(manager: &SessionManager) -> Result<(), AppError> {
    if matches!(manager.lock().session, Session::Locked) {
        return Err(ApiError::Locked.into());
    }
    Ok(())
}

/// Tests the service of `account` and connects to it as `kind`. `granted` says that the server
/// made the app password for this device alone. `claim` runs once the round lock is held, and
/// may still refuse. If the vault locks meanwhile, the account stays in memory until it is
/// unlocked.
pub(super) fn connect_account<H: Http + Send + 'static>(
    manager: &SessionManager,
    kind: RemoteKind,
    (account, granted): (Account, bool),
    http: impl Fn() -> H,
    claim: impl FnOnce() -> Result<(), AppError>,
) -> Result<SyncStatus, AppError> {
    let device = manager.lock().device.id.to_string();
    let writing = check(http(), &account, &device)?;
    let rounds = manager.rounds();
    claim()?;
    let salt = salt_for(manager, &account)?;
    let sign_in = DavSignIn {
        account,
        writing,
        salt,
        device,
        granted,
    };
    let config = RemoteConfig {
        kind,
        location: Some(sign_in.location()),
        ..RemoteConfig::default()
    };
    let remote = sign_in.remote(http());
    adopt_during(
        manager,
        &rounds,
        (config, Some(SignIn::WebDav(sign_in))),
        Box::new(remote),
    )
}

/// The salt of the present connection if it is to the same account, so the place is known
/// again; else a new one.
fn salt_for(manager: &SessionManager, account: &Account) -> Result<String, AppError> {
    if let Some(SignIn::WebDav(known)) = &manager.lock().token {
        let same =
            known.account.address() == account.address() && known.account.user() == account.user();
        if same {
            return Ok(known.salt.clone());
        }
    }
    let random = || DeviceId::random().map(|id| id.to_string());
    let salt = random().and_then(|first| Ok(format!("{first}{}", random()?)));
    salt.map_err(|_err| AppError::unsupported("no randomness available"))
}

impl DavSignIn {
    /// A fingerprint of the place for `remote.json`, which nobody can guess without the salt.
    pub(crate) fn location(&self) -> String {
        let place = Zeroizing::new(format!(
            "webdav {} {} {}",
            self.salt,
            self.account.address().as_text(),
            self.account.user()
        ));
        content_hash(place.as_bytes())
    }

    /// The remote it signs in to.
    pub(crate) fn remote<H: Http>(&self, http: H) -> WebDavRemote<H> {
        WebDavRemote::new(http, self.account.copy(), self.writing, &self.device)
    }
}
