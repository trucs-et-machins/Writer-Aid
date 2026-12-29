//! What an independent review found (2026-12-29): each case once left an app password where it should not be, or lost it.

use std::sync::atomic::{AtomicUsize, Ordering};

use wa_api::{DisconnectRemote, LockVault, RekeyStep, RemoteKind, StartRekey, SyncPhase};
use wa_vault::Format;

use super::browser::{Server, begin, finish};
use super::connect;
use super::fake::{Fake, Style};
use crate::fence::Fence;
use crate::sync::{cancel_with, nextcloud_finish_with, webdav_file};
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
