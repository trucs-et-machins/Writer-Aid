//! Signing in to Nextcloud through the browser ("login flow v2"): the server hands out an app
//! password once access was granted, so the writer types none.
//!
//! The server names pages of its own in its answers. Only their paths are used, on the address
//! the writer typed: behind some proxies it names itself with `http`.

use std::fmt;

use serde::Deserialize;

use super::Secret;
use super::account::Account;
use super::place::Address;
use crate::encode::form_encode;
use crate::error::SyncError;
use crate::http::{Http, HttpRequest, HttpResponse};

/// How long the server keeps a sign-in, in milliseconds.
pub const LIFETIME_MS: i64 = 20 * 60_000;
/// The name the server gives the app password.
const APP: &str = "Writer Aid";
/// The longest answer read.
const CAP: u64 = 64 * 1024;
const NOT_NEXTCLOUD: &str =
    "no Nextcloud answered at that address. Type the address you open in your browser";

/// A sign-in that waits for the writer to grant access.
pub struct SignInPage {
    server: Address,
    /// Trades for the password once access was granted.
    token: Secret,
    poll: String,
    login: String,
}

impl fmt::Debug for SignInPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<sign-in>")
    }
}

#[derive(Deserialize)]
struct Begun {
    poll: Poll,
    login: String,
}

#[derive(Deserialize)]
struct Poll {
    token: String,
    endpoint: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Granted {
    login_name: String,
    app_password: String,
}

impl SignInPage {
    /// Asks the server for a sign-in.
    ///
    /// # Errors
    /// `Address` when no Nextcloud answers there, or it names a page elsewhere; otherwise as
    /// [`Http::request`].
    pub fn begin(http: &mut dyn Http, server: Address) -> Result<Self, SyncError> {
        let url = format!("{}/index.php/login/v2", server.as_text());
        let reply = post(http, &url, b"")?;
        let begun = (reply.status == 200)
            .then(|| serde_json::from_slice::<Begun>(&reply.body).ok())
            .flatten()
            .ok_or(SyncError::Address(NOT_NEXTCLOUD))?;
        let here = |named: &str| server.same(named).ok_or(SyncError::Address(NOT_NEXTCLOUD));
        Ok(Self {
            poll: here(&begun.poll.endpoint)?,
            login: here(&begun.login)?,
            token: Secret::new(begun.poll.token),
            server,
        })
    }

    /// The page where the writer signs in, for the system's browser.
    pub fn login_url(&self) -> &str {
        &self.login
    }

    /// The account, once access was granted; `None` while it waits. The server tells it once.
    ///
    /// # Errors
    /// `Offline` when it cannot be asked now; `Protocol` for an answer that makes no sense.
    pub fn poll(&self, http: &mut dyn Http) -> Result<Option<Account>, SyncError> {
        let body = Secret::new(format!("token={}", form_encode(self.token.expose())));
        let mut reply = post(http, &self.poll, body.expose().as_bytes())?;
        match reply.status {
            404 => return Ok(None),
            200 => {},
            status => return Err(SyncError::Offline(format!("the server answered {status}"))),
        }
        let granted = serde_json::from_slice::<Granted>(&reply.body);
        zeroize::Zeroize::zeroize(&mut reply.body);
        let granted = granted.map_err(|_err| SyncError::Protocol("no account".to_owned()))?;
        let password = Secret::new(granted.app_password);
        let files = self.server.clone().nextcloud_files();
        Account::new(files, &granted.login_name, password.expose()).map(Some)
    }
}

/// Tells the server that the app password of `account` is no longer used.
///
/// # Errors
/// As [`Http::request`]; `Protocol` when the server did not withdraw it.
pub fn withdraw(http: &mut dyn Http, account: &Account) -> Result<(), SyncError> {
    let files = account.address().as_text();
    let server = files
        .strip_suffix(super::place::NEXTCLOUD)
        .ok_or_else(|| SyncError::Protocol("not a Nextcloud account".to_owned()))?;
    let basic = account.basic();
    let reply = http.request(&HttpRequest {
        method: "DELETE",
        url: &format!("{server}/ocs/v2.php/core/apppassword"),
        headers: &[
            ("Authorization", basic.expose()),
            ("OCS-APIRequest", "true"),
        ],
        body: b"",
        cap: CAP,
        cut: false,
    })?;
    if reply.status == 200 {
        Ok(())
    } else {
        Err(SyncError::Protocol(format!(
            "the server answered {}",
            reply.status
        )))
    }
}

fn post(http: &mut dyn Http, url: &str, body: &[u8]) -> Result<HttpResponse, SyncError> {
    http.request(&HttpRequest {
        method: "POST",
        url,
        headers: &[
            ("User-Agent", APP),
            ("Accept", "application/json"),
            ("Content-Type", "application/x-www-form-urlencoded"),
        ],
        body,
        cap: CAP,
        cut: false,
    })
}

#[cfg(test)]
mod tests;
