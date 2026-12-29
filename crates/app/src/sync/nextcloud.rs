//! Signing in to Nextcloud through the browser: begin, ask until access is granted, connect.
//!
//! The server tells the app password once. So it is only asked for while it can be used at
//! once, and kept in memory with the sign-in until the place is connected. A password that is
//! not used after all is withdrawn.

use std::sync::{Arc, Mutex, PoisonError};

use wa_api::{NextcloudStart, RemoteKind, SyncStatus};
use wa_domain::Timestamp;
use wa_sync::webdav::nextcloud::{LIFETIME_MS, SignInPage, withdraw};
use wa_sync::webdav::{Account, Address};
use wa_sync::{Http, UreqHttp};

use super::webdav::{connect_account, refuse_locked};
use crate::error::AppError;
use crate::session::{Inner, SessionManager};

/// A Nextcloud sign-in under way.
pub(crate) struct NextcloudLogin {
    page: SignInPage,
    started: Timestamp,
    /// The account, from the moment the server told it.
    account: Mutex<Option<Account>>,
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
        account: Mutex::new(None),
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
    let login = manager.lock().nextcloud.take();
    if let Some(account) = login.as_deref().and_then(NextcloudLogin::account) {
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
    if login.account().is_none() {
        let told = login.page.poll(&mut http())?;
        if told.is_none() {
            return Ok(None);
        }
        *login.account.lock().unwrap_or_else(PoisonError::into_inner) = told;
    }
    let Some(account) = login.account() else {
        return Ok(None);
    };
    let claim = || {
        let mut inner = manager.lock();
        let waiting = inner.nextcloud.as_ref();
        if waiting.is_some_and(|waiting| Arc::ptr_eq(waiting, &login)) {
            inner.nextcloud = None;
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
    /// A copy of the account the server told, if it did.
    fn account(&self) -> Option<Account> {
        let told = self.account.lock().unwrap_or_else(PoisonError::into_inner);
        told.as_ref().map(Account::copy)
    }
}

fn start_of(login: &NextcloudLogin) -> NextcloudStart {
    NextcloudStart {
        login_url: login.page.login_url().to_owned(),
    }
}
