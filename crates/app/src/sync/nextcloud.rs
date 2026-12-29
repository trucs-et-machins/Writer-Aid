//! Signing in to Nextcloud through the browser: begin, ask until access is granted, connect.
//!
//! The server tells the app password once. So it is only asked for while it can be used at
//! once, and kept in memory with the sign-in until the place is connected. A password that is
//! not used after all is withdrawn.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use wa_api::{NextcloudStart, RemoteKind, SyncStatus};
use wa_domain::Timestamp;
use wa_sync::webdav::nextcloud::{LIFETIME_MS, SignInPage, withdraw};
use wa_sync::webdav::{Account, Address};
use wa_sync::{Http, UreqHttp};
use wa_vault::Vault;

use super::token;
use super::webdav::{connect_account, refuse_locked};
use crate::error::AppError;
use crate::session::{Inner, SessionManager};

/// A Nextcloud sign-in under way.
pub(crate) struct NextcloudLogin {
    page: SignInPage,
    started: Timestamp,
    /// The account, from the moment the server told it.
    account: Mutex<Told>,
    /// Whether a `sync.nextcloud_finish` is at work: a second one only waits.
    busy: AtomicBool,
}

/// The account of a sign-in. A lock seals it, so no password outlives the open vault.
#[derive(Default)]
enum Told {
    #[default]
    NotYet,
    Plain(Account),
    Sealed(Vec<u8>),
}

const EXPIRED: &str = "the Nextcloud sign-in expired or was cancelled: start again";

/// `sync.nextcloud_begin`: asks the server for its page; the shell opens it.
pub(super) fn begin(manager: &SessionManager, address: &str) -> Result<NextcloudStart, AppError> {
    begin_with(manager, address, &mut UreqHttp::new())
}

/// [`begin`] over any HTTP client.
pub(crate) fn begin_with(
    manager: &SessionManager,
    address: &str,
    http: &mut dyn Http,
) -> Result<NextcloudStart, AppError> {
    let page = SignInPage::begin(http, Address::nextcloud(address)?)?;
    let login = NextcloudLogin {
        page,
        started: manager.clock.now(),
        account: Mutex::default(),
        busy: AtomicBool::new(false),
    };
    let start = start_of(&login);
    manager.lock().nextcloud = Some(Arc::new(login));
    Ok(start)
}

/// `sync.nextcloud_pending`: the sign-in waiting, in any session state.
pub(crate) fn pending(manager: &SessionManager) -> Option<NextcloudStart> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    expire(&mut inner, now);
    inner.nextcloud.as_deref().map(start_of)
}

/// `sync.nextcloud_cancel`: drops the sign-in, and withdraws a password it already got.
pub(super) fn cancel(manager: &SessionManager) {
    cancel_with(manager, &mut UreqHttp::new());
}

/// [`cancel`] over any HTTP client.
pub(crate) fn cancel_with(manager: &SessionManager, http: &mut dyn Http) {
    let _not_while_connecting = manager.rounds();
    let login = manager.lock().nextcloud.take();
    if let Some(account) = login.and_then(|login| login.account(manager)) {
        withdrawn(http, &account);
    }
}

/// `sync.nextcloud_finish`: asks once whether access was granted, then connects.
pub(super) fn finish(manager: &SessionManager) -> Result<Option<SyncStatus>, AppError> {
    finish_with(manager, UreqHttp::new)
}

/// [`finish`] over the HTTP clients `http` makes.
pub(crate) fn finish_with<H: Http + Send + 'static>(
    manager: &SessionManager,
    http: impl Fn() -> H,
) -> Result<Option<SyncStatus>, AppError> {
    let now = manager.clock.now();
    let login = {
        let mut inner = manager.lock();
        expire(&mut inner, now);
        inner.nextcloud.clone()
    };
    let login = login.ok_or_else(|| AppError::invalid(EXPIRED))?;
    refuse_locked(manager)?;
    if login.busy.swap(true, Ordering::AcqRel) {
        return Ok(None);
    }
    let finished = finish_one(manager, &login, http);
    login.busy.store(false, Ordering::Release);
    finished
}

/// The only `finish` at work for `login`. Connecting ends the sign-in; a failure keeps it, with
/// the password the server told only once.
fn finish_one<H: Http + Send + 'static>(
    manager: &SessionManager,
    login: &Arc<NextcloudLogin>,
    http: impl Fn() -> H,
) -> Result<Option<SyncStatus>, AppError> {
    if matches!(*login.told(), Told::NotYet) {
        let Some(account) = login.page.poll(&mut http())? else {
            return Ok(None);
        };
        *login.told() = Told::Plain(account);
    }
    let Some(account) = login.account(manager) else {
        return Err(AppError::invalid(EXPIRED));
    };
    let claim = || {
        let inner = manager.lock();
        let waiting = inner.nextcloud.as_ref();
        if waiting.is_some_and(|waiting| Arc::ptr_eq(waiting, login)) {
            return Ok(());
        }
        drop(inner);
        withdrawn(&mut http(), &account);
        Err(AppError::invalid(EXPIRED))
    };
    let taken = (account.copy(), true);
    connect_account(manager, RemoteKind::Nextcloud, taken, &http, claim).map(Some)
}

/// Asks the server to forget an app password this device does not use any more.
pub(super) fn withdrawn(http: &mut dyn Http, account: &Account) {
    if withdraw(http, account).is_err() {
        log::warn!("an unused Nextcloud app password could not be withdrawn");
    }
}

/// Drops a sign-in that waited too long, or whose clock ran backwards.
pub(super) fn expire(inner: &mut Inner, now: Timestamp) {
    let old = inner.nextcloud.as_ref().is_some_and(|login| {
        let age = now.millis().saturating_sub(login.started.millis());
        !(0..LIFETIME_MS).contains(&age)
    });
    if old {
        inner.nextcloud = None;
    }
}

impl NextcloudLogin {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.account.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A copy of the account the server told, if it did and it can be read now. Never holds
    /// both locks: a lock of the vault takes them the other way round.
    fn account(&self, manager: &SessionManager) -> Option<Account> {
        let sealed = match &*self.told() {
            Told::NotYet => None,
            Told::Plain(account) => return Some(account.copy()),
            Told::Sealed(sealed) => Some(sealed.clone()),
        }?;
        let mut inner = manager.lock();
        token::open_account(inner.session.unlocked_mut()?.vault(), &sealed).ok()
    }

    /// The vault locks: seals an account the server told already.
    pub(crate) fn seal(&self, vault: &Vault) {
        let mut told = self.told();
        if let Told::Plain(account) = &*told {
            *told = token::seal_account(vault, account).map_or(Told::NotYet, Told::Sealed);
        }
    }
}

fn start_of(login: &NextcloudLogin) -> NextcloudStart {
    NextcloudStart {
        login_url: login.page.login_url().to_owned(),
    }
}
