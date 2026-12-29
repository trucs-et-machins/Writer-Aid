//! What an independent review found (2026-12-29): each case once lost sync or left a password.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use wa_api::{
    CheckForget, ConnectWebDav, DisconnectRemote, ForgetVault, ImportImage, LockVault, RekeyStep,
    RemoteKind, StartRekey, SyncNow, SyncPhase,
};
use wa_sync::{Http, HttpRequest, HttpResponse, SyncError};
use wa_vault::Format;

use super::browser::{Server, begin, finish};
use super::fake::{ADDRESS, Fake, PASSWORD, Style, USER};
use super::{connect, reopen};
use crate::fence::Fence;
use crate::sync::{cancel_with, connect_with, nextcloud_finish_with, webdav_file};
use crate::tests::image_import::{pick, png};
use crate::tests::join::{save, unlock};
use crate::tests::lineage::PAGE;
use crate::tests::{Device, PASSPHRASE};

const NEW: &str = "synthetic passphrase after the re-key";

/// The UI asks every few seconds; connecting takes longer than that.
#[test]
fn a_second_finish_while_the_first_connects_does_not_withdraw_the_password() {
    let server = Server::new();
    let (device, _words) = Device::created();
    begin(&device, &server);
    server.grant();
    let calls = AtomicUsize::new(0);
    let late = nextcloud_finish_with(&device.manager, || {
        // 0: the poll. 1: the connect test: meanwhile the next tick of the UI finishes first.
        if calls.fetch_add(1, Ordering::SeqCst) == 1 {
            assert_eq!(finish(&device, &server).unwrap(), None, "one at a time");
        }
        server.clone()
    });
    assert!(late.unwrap().is_some());
    let used = device.manager.lock().remote.kind;
    assert_eq!(used, RemoteKind::Nextcloud, "connected");
    assert_eq!(server.counts().1, 0, "and its password still works");
}

#[test]
fn a_password_that_could_not_be_used_yet_is_kept_and_cancelling_withdraws_it() {
    let server = Server::new();
    let phone = Device::new(Fence::Dev);
    begin(&phone, &server);
    server.grant();
    let no_vault = finish(&phone, &server).unwrap_err();
    assert!(no_vault.to_string().contains("no vault there yet"));
    assert!(phone.ask(&wa_api::NextcloudPending).unwrap().is_some());
    let (laptop, _words) = Device::created();
    connect(&laptop, &server.files);
    assert!(finish(&phone, &server).unwrap().is_some(), "worked later");
    assert_eq!(server.counts(), (1, 0), "asked for once");
    let other = Device::new(Fence::Dev);
    let empty = Server::new();
    begin(&other, &empty);
    empty.grant();
    finish(&other, &empty).unwrap_err();
    cancel_with(&other.manager, &mut empty.clone());
    assert_eq!(empty.counts().1, 1, "withdrawn");
}

#[test]
fn a_password_told_leaves_memory_at_a_lock() {
    let server = Server::new();
    let (device, _words) = Device::created();
    begin(&device, &server);
    server.grant();
    server.files.server().statuses.push_back(503);
    finish(&device, &server).unwrap_err();
    device.ask(&LockVault).unwrap();
    cancel_with(&device.manager, &mut server.clone());
    assert_eq!(
        server.counts().1,
        0,
        "the locked app still had the password in memory"
    );
}

fn paused(device: &Device, fake: &Fake) {
    unlock(device, PASSPHRASE).unwrap();
    reopen(device, fake);
    let asked = fake.server().requests.len();
    device.manager.clock.advance(3_600_000);
    crate::sync::tick_sync(&device.manager);
    let problem = device.manager.lock().sync.problem;
    assert!(
        fake.server().requests.len() > asked,
        "no background round: {problem:?}"
    );
}

#[test]
fn syncing_while_locked_does_not_pause_sync_after_the_unlock() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    device.ask(&LockVault).unwrap();
    paused(&device, &fake);
}

/// Stops at the second download of `vault.json` of an armed round until told to go on.
#[derive(Clone)]
struct Stops {
    fake: Fake,
    armed: Arc<AtomicBool>,
    seen: Arc<AtomicUsize>,
    here: Sender<()>,
    go: Arc<Mutex<Receiver<()>>>,
}

impl Http for Stops {
    fn post(&mut self, _: &str, _: &[(&str, &str)], _: &[u8]) -> Result<HttpResponse, SyncError> {
        Err(SyncError::Auth)
    }
    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        let header = request.method == "GET" && request.url.ends_with("v2/vault.json");
        if header
            && self.armed.load(Ordering::SeqCst)
            && self.seen.fetch_add(1, Ordering::SeqCst) == 1
        {
            self.armed.store(false, Ordering::SeqCst);
            let go = self
                .go
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let told = self.here.send(()).is_ok() && go.recv().is_ok();
            drop(go);
            if !told {
                return Err(SyncError::Offline("the test ended".to_owned()));
            }
        }
        self.fake.request(request)
    }
}

/// Auto-lock at the end of a round that kept a conflict copy, so a second pass follows.
#[test]
fn a_lock_during_a_round_does_not_pause_sync_after_the_unlock() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    let (here, reached) = channel();
    let (go, wait) = channel();
    let http = Stops {
        fake: fake.clone(),
        armed: Arc::default(),
        seen: Arc::default(),
        here,
        go: Arc::new(Mutex::new(wait)),
    };
    connect_with(&device.manager, call(), || http.clone()).unwrap();
    let phone = Device::new(Fence::Dev);
    connect(&phone, &fake);
    unlock(&phone, PASSPHRASE).unwrap();
    save(&phone, PAGE, "from the phone");
    phone.ask(&SyncNow).unwrap();
    save(&device, PAGE, "from the laptop");
    http.armed.store(true, Ordering::SeqCst);
    std::thread::scope(|scope| {
        let round = scope.spawn(|| device.ask(&SyncNow).unwrap());
        reached.recv().unwrap();
        device.ask(&LockVault).unwrap();
        go.send(()).unwrap();
        let _status = round.join().unwrap();
    });
    paused(&device, &fake);
}

fn call() -> ConnectWebDav {
    ConnectWebDav {
        service: RemoteKind::WebDav,
        address: ADDRESS.to_owned(),
        user: USER.to_owned(),
        password: PASSWORD.to_owned(),
    }
}

#[test]
fn forgetting_a_locked_vault_does_not_call_a_displaced_text_synced() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    let id = wa_workspace::demo_page_id(PAGE);
    let path = format!("Writer Aid/v2/pages/{id}.wa");
    let old = fake.server().content(&path).unwrap();
    save(&device, PAGE, "Loses a race.");
    assert_eq!(device.ask(&SyncNow).unwrap().pending, 0, "sent");
    fake.server().store(&path, &old);
    device.ask(&LockVault).unwrap();
    let check = device.ask(&CheckForget).unwrap();
    let gone = device.ask(&ForgetVault {
        confirm: "forget".to_owned(),
        lose_unsynced: false,
    });
    assert!(
        check.unsynced > 0 && gone.is_err(),
        "the only copy was here"
    );
}

#[test]
fn disconnecting_after_a_re_key_leaves_no_password_on_the_disk() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    let new = NEW.to_owned();
    let current = PASSPHRASE.to_owned();
    let done = device.ask(&StartRekey { current, new }).unwrap();
    assert_eq!(done.step, RekeyStep::Words);
    device.ask(&DisconnectRemote).unwrap();
    assert!(
        !webdav_file(&device.manager.paths).exists(),
        "the slot in use"
    );
    let old = webdav_file(&device.manager.paths.of(Format::V2));
    assert!(!old.exists(), "the slot left behind");
}

/// A server that takes no upload of a picture: 413, as behind a proxy with a size limit.
#[derive(Clone)]
struct Small(Fake);

impl Http for Small {
    fn post(&mut self, _: &str, _: &[(&str, &str)], _: &[u8]) -> Result<HttpResponse, SyncError> {
        Err(SyncError::Auth)
    }
    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        let blob =
            |&(name, value): &(&str, &str)| name == "Destination" && value.contains("/blobs/");
        if request.headers.iter().any(blob) {
            return Ok(HttpResponse {
                status: 413,
                headers: std::collections::BTreeMap::new(),
                body: Vec::new(),
            });
        }
        self.0.request(request)
    }
}

#[test]
fn a_picture_too_large_for_the_server_does_not_stop_a_re_key() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect_with(&device.manager, call(), || Small(fake.clone())).unwrap();
    let token = pick(&device, png());
    let anyway = true;
    device.ask(&ImportImage { token, anyway }).unwrap();
    let status = device.ask(&SyncNow).unwrap();
    assert_eq!(
        status.phase,
        SyncPhase::Idle,
        "an ordinary round copes: {status:?}"
    );
    let new = NEW.to_owned();
    let current = PASSPHRASE.to_owned();
    let done = device.ask(&StartRekey { current, new });
    assert!(done.is_ok(), "the passphrase can be changed: {done:?}");
}

/// 403 for one listing, as a firewall in front of the server answers now and then.
#[test]
fn a_listing_refused_once_does_not_pause_sync_for_good() {
    let fake = Fake::new(Style::Nextcloud);
    let (device, _words) = Device::created();
    connect(&device, &fake);
    fake.server().statuses.push_back(403);
    device.ask(&LockVault).unwrap();
    paused(&device, &fake);
}

fn granted() -> (Server, Device) {
    let server = Server::new();
    let (device, _words) = Device::created();
    begin(&device, &server);
    server.grant();
    finish(&device, &server).unwrap().unwrap();
    (server, device)
}

#[test]
fn disconnecting_while_locked_forgets_the_password_here() {
    let (server, device) = granted();
    device.ask(&LockVault).unwrap();
    crate::sync::disconnect_with(&device.manager, &mut server.clone()).unwrap();
    assert!(
        !webdav_file(&device.manager.paths).exists(),
        "forgotten here"
    );
    assert_eq!(
        server.counts().1,
        0,
        "a sealed password cannot be withdrawn"
    );
}

#[test]
fn signing_in_again_withdraws_the_password_it_replaces() {
    let (server, device) = granted();
    "a second password".clone_into(&mut server.files.server().password);
    begin(&device, &server);
    server.grant();
    finish(&device, &server).unwrap().unwrap();
    assert_eq!(server.counts().1, 1, "the first one is not used any more");
}
