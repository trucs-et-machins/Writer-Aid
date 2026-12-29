//! The Nextcloud sign-in through the browser: the server tells the app password only once.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use wa_api::{ApiError, LockVault, NextcloudPending, RemoteKind, SyncPhase};
use wa_sync::{Http, HttpRequest, HttpResponse, SyncError};

use super::fake::{Fake, Style, USER};
use super::{reopen, words};
use crate::sync::{begin_with, cancel_with, disconnect_with, nextcloud_finish_with};
use crate::tests::join::unlock;
use crate::tests::{Device, PASSPHRASE};

/// A Nextcloud: its sign-in pages, and the fake for its files.
#[derive(Clone)]
pub(super) struct Server {
    pub(super) files: Fake,
    pages: Arc<Mutex<Pages>>,
}

#[derive(Default)]
struct Pages {
    /// Access was granted and the password not told yet.
    granted: bool,
    polls: usize,
    withdrawn: usize,
    /// The address is some other website.
    web_page: bool,
}

impl Server {
    pub(super) fn new() -> Self {
        Self {
            files: Fake::new(Style::Nextcloud),
            pages: Arc::default(),
        }
    }

    fn page(&self, method: &str, url: &str) -> Option<(u16, String)> {
        let mut pages = self
            .pages
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let password = self.files.server().password.clone();
        let told = format!(r#"{{"server":"x","loginName":"{USER}","appPassword":"{password}"}}"#);
        let begun = r#"{"poll":{"token":"t","endpoint":"http://dav.example/login/v2/poll"},"login":"http://dav.example/login/v2/flow/abc"}"#;
        match (method, url.strip_prefix("https://dav.example")?) {
            ("POST", _) if pages.web_page => Some((200, "<html>".to_owned())),
            ("POST", "/index.php/login/v2") => Some((200, begun.to_owned())),
            ("POST", "/login/v2/poll") => {
                pages.polls += 1;
                let granted = core::mem::take(&mut pages.granted);
                Some(if granted {
                    (200, told)
                } else {
                    (404, "[]".to_owned())
                })
            },
            ("DELETE", "/ocs/v2.php/core/apppassword") => {
                pages.withdrawn += 1;
                Some((200, String::new()))
            },
            _ => None,
        }
    }

    pub(super) fn grant(&self) {
        self.pages.lock().unwrap().granted = true;
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        let pages = self.pages.lock().unwrap();
        (pages.polls, pages.withdrawn)
    }
}

impl Http for Server {
    fn post(&mut self, _: &str, _: &[(&str, &str)], _: &[u8]) -> Result<HttpResponse, SyncError> {
        Err(SyncError::Protocol("not used".to_owned()))
    }

    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        match self.page(request.method, request.url) {
            Some((status, body)) => Ok(HttpResponse {
                status,
                headers: BTreeMap::new(),
                body: body.into_bytes(),
            }),
            None => self.files.request(request),
        }
    }
}

pub(super) fn begin(device: &Device, server: &Server) -> String {
    let start = begin_with(
        &device.manager,
        "dav.example/apps/files",
        &mut server.clone(),
    );
    start.unwrap().login_url
}

pub(super) fn finish(
    device: &Device,
    server: &Server,
) -> Result<Option<wa_api::SyncStatus>, ApiError> {
    nextcloud_finish_with(&device.manager, || server.clone()).map_err(ApiError::from)
}

#[test]
fn granting_access_connects_and_disconnecting_withdraws_the_password() {
    let server = Server::new();
    let (device, _words) = Device::created();
    let page = begin(&device, &server);
    assert_eq!(page, "https://dav.example/login/v2/flow/abc", "never http");
    assert_eq!(finish(&device, &server).unwrap(), None, "still waiting");
    server.grant();
    let status = finish(&device, &server).unwrap().unwrap();
    assert_eq!(
        (status.remote, status.phase),
        (RemoteKind::Nextcloud, SyncPhase::Idle)
    );
    assert_eq!(device.ask(&NextcloudPending).unwrap(), None, "done");
    disconnect_with(&device.manager, &mut server.clone()).unwrap();
    assert_eq!(server.counts().1, 1, "withdrawn once");
}

#[test]
fn a_lock_meanwhile_costs_nothing() {
    let server = Server::new();
    let (device, _words) = Device::created();
    let page = begin(&device, &server);
    device.ask(&LockVault).unwrap();
    server.grant();
    assert_eq!(finish(&device, &server), Err(ApiError::Locked));
    assert_eq!(server.counts().0, 0, "not asked while it could not be kept");
    let waiting = device.ask(&NextcloudPending).unwrap().unwrap();
    assert_eq!(waiting.login_url, page, "still offered");
    unlock(&device, PASSPHRASE).unwrap();
    assert!(finish(&device, &server).unwrap().is_some(), "connected");
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    reopen(&device, &server.files);
}

#[test]
fn a_password_told_once_survives_a_failed_connection() {
    let server = Server::new();
    let (device, _words) = Device::created();
    begin(&device, &server);
    server.grant();
    server.files.server().statuses.push_back(503);
    assert!(
        finish(&device, &server).is_err(),
        "the files did not answer"
    );
    assert!(finish(&device, &server).unwrap().is_some(), "tried again");
    assert_eq!(server.counts(), (1, 0), "asked for once, not withdrawn");
}

#[test]
fn a_sign_in_cancelled_or_too_old_ends() {
    let server = Server::new();
    let (device, _words) = Device::created();
    begin(&device, &server);
    server.grant();
    server.files.server().statuses.push_back(503);
    finish(&device, &server).unwrap_err();
    cancel_with(&device.manager, &mut server.clone());
    assert_eq!(server.counts().1, 1, "a password already told is withdrawn");
    assert!(matches!(
        finish(&device, &server),
        Err(ApiError::Invalid(_))
    ));
    begin(&device, &server);
    device.manager.clock.advance(21 * 60_000);
    assert_eq!(device.ask(&NextcloudPending).unwrap(), None, "expired");
}

#[test]
fn an_address_without_a_nextcloud_says_so() {
    let (device, _words) = Device::created();
    let mut server = Server::new();
    server.pages.lock().unwrap().web_page = true;
    let found = begin_with(&device.manager, "dav.example", &mut server);
    assert!(words(found.unwrap_err()).contains("no Nextcloud answered"));
    assert_eq!(device.ask(&NextcloudPending).unwrap(), None);
}
