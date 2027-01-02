//! Two devices through one folder where one is a phone, and what a phone refuses while
//! another tool is still copying the vault there.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use wa_api::{
    ConfirmNewWords, ConnectFolder, DisconnectRemote, GetNewWords, MakeFolder, Request,
    SessionState, StartRekey, StorageAccess, SyncNow, SyncPhase,
};
use wa_vault::HEADER_FILE;

use super::join::{body, save, unlock};
use super::phone_fake::{Phone, text};
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;
use crate::paths::Paths;
use crate::phone::AskPhone;
use crate::session::SessionManager;

fn connect(device: &Device, path: &str) -> Result<SyncPhase, String> {
    let path = path.to_owned();
    let status = device.ask(&ConnectFolder { path });
    status.map(|it| it.phase).map_err(|why| why.to_string())
}

/// A computer's vault, uploaded to a folder that a phone holds.
fn uploaded(phone: &Phone) -> (Device, PathBuf) {
    let (computer, _words) = Device::created();
    let path = phone.folder("Sync");
    assert_eq!(connect(&computer, &path), Ok(SyncPhase::Idle));
    (computer, PathBuf::from(path))
}

fn phone_device(phone: &Phone) -> Device {
    let device = Device::new(Fence::Dev);
    phone.hand_to(&device);
    device
}

#[test]
fn a_phone_joins_and_both_keep_each_others_writing() {
    let phone = Phone::new();
    let (computer, place) = uploaded(&phone);
    let joined = phone_device(&phone);
    assert_eq!(connect(&joined, &text(&place)), Ok(SyncPhase::Idle));
    assert_eq!(joined.state(), SessionState::Locked);
    unlock(&joined, PASSPHRASE).unwrap();
    save(&joined, "s_lamp", "From the phone.");
    assert_eq!(joined.ask(&SyncNow).unwrap().phase, SyncPhase::Idle);
    computer.ask(&SyncNow).unwrap();
    assert_eq!(body(&computer, "s_lamp"), "From the phone.");
}

#[test]
fn a_phone_creates_a_new_place_in_a_folder_it_made() {
    let phone = Phone::new();
    let (device, _words) = Device::created();
    phone.hand_to(&device);
    let (inside, name) = (text(&phone.own()), "Fresh".to_owned());
    let made = device.ask(&MakeFolder { inside, name }).unwrap();
    let path = made.here.path.unwrap();
    assert_eq!(connect(&device, &path), Ok(SyncPhase::Idle));
    assert!(phone.own().join("Fresh/v2").join(HEADER_FILE).is_file());
}

#[test]
fn a_half_copied_vault_is_not_given_a_second_header() {
    let phone = Phone::new();
    let (_computer, place) = uploaded(&phone);
    fs::remove_file(place.join("v2").join(HEADER_FILE)).unwrap();
    let held = files_under(&place);
    let (other, _words) = Device::created();
    phone.hand_to(&other);
    let why = connect(&other, &text(&place)).unwrap_err();
    assert!(why.contains("part of a vault"), "{why}");
    assert!(!why.contains(&text(&phone.own())), "no paths: {why}");
    assert!(files_under(&place) == held, "nothing uploaded");
    assert!(!other.manager.paths.remote().exists(), "not connected");

    let joining = phone_device(&phone);
    let waits = connect(&joining, &text(&place)).unwrap_err();
    assert!(waits.contains("Syncthing"), "{waits}");
    let computer = Device::new(Fence::Dev);
    let usual = connect(&computer, &text(&place)).unwrap_err();
    assert!(!usual.contains("Syncthing"), "as before: {usual}");
}

/// The first round can be cut before it put our header there, and a sync tool can fill the
/// folder before the next one.
#[test]
fn a_folder_filled_after_a_cut_first_round_gets_no_second_header() {
    let mut cut = 0;
    for answers in 0..12 {
        let phone = Phone::new();
        let (_computer, theirs) = uploaded(&phone);
        let (device, _words) = Device::created();
        phone.hand_to(&device);
        let place = PathBuf::from(phone.folder("New"));
        phone.revoke_after(answers);
        let connected = connect(&device, &text(&place));
        phone.set(StorageAccess::On);
        let header = place.join("v2").join(HEADER_FILE);
        if connected.is_err() || header.exists() {
            continue;
        }
        cut += 1;
        fs::create_dir_all(place.join("v2")).unwrap();
        fs::rename(theirs.join("v2/pages"), place.join("v2/pages")).unwrap();
        let held = files_under(&place);
        let status = device.ask(&SyncNow).unwrap();
        let SyncPhase::Error(why) = &status.phase else {
            panic!("{answers}: {status:?}");
        };
        assert!(why.contains("part of a vault"), "{why}");
        assert_eq!(status.last_success, None);
        assert!(connect(&device, &text(&place)).is_err(), "nor connected");
        assert!(files_under(&place) == held, "nothing uploaded");
    }
    assert!(cut > 0, "no first round was cut before its header");
}

#[test]
fn a_copy_that_has_only_just_begun_gets_no_second_header() {
    let phone = Phone::new();
    let (device, _words) = Device::created();
    phone.hand_to(&device);
    let generation = "v3/0123456789abcdefghjkmnpqrs/pages";
    for begun in ["v2/pages", generation] {
        let place = phone.folder(&format!("{}/.stfolder", begun.replace('/', "-")));
        let place = PathBuf::from(place).parent().unwrap().to_owned();
        fs::create_dir_all(place.join(begun)).unwrap();
        let hidden = place.join(begun).join(".syncthing.0123.wa.tmp");
        wa_vault::fsx::write_atomic(&hidden, b"half").unwrap();
        let why = connect(&device, &text(&place)).unwrap_err();
        assert!(why.contains("part of a vault"), "{begun}: {why}");
        assert_eq!(files_under(&place).len(), 1, "{begun}: nothing uploaded");
    }
}

#[test]
fn a_computer_still_takes_a_place_without_a_header_for_a_first_upload() {
    let phone = Phone::new();
    let (first, place) = uploaded(&phone);
    first.ask(&DisconnectRemote).unwrap();
    fs::remove_file(place.join("v2").join(HEADER_FILE)).unwrap();
    assert_eq!(connect(&first, &text(&place)), Ok(SyncPhase::Idle));
}

/// A phone that checks, at every answer, that the session lock is free.
fn watching(phone: &Phone, manager: &Weak<SessionManager>, asked: &Arc<AtomicUsize>) -> AskPhone {
    let (ask, manager, asked) = (phone.ask(), Weak::clone(manager), Arc::clone(asked));
    Arc::new(move || {
        if let Some(manager) = manager.upgrade() {
            assert!(
                manager.inner.try_lock().is_ok(),
                "asked under the session lock"
            );
            asked.fetch_add(1, Ordering::SeqCst);
        }
        ask()
    })
}

#[test]
fn the_phone_is_never_asked_under_the_session_lock() {
    let phone = Phone::new();
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().to_path_buf());
    let manager = SessionManager::start(paths, Fence::Dev, Box::new(|_event| {})).unwrap();
    let manager = Arc::new(manager);
    let asked = Arc::new(AtomicUsize::new(0));
    let ask = watching(&phone, &Arc::downgrade(&manager), &asked);
    assert!(manager.phone.set(ask).is_ok());
    let send = |request: Request| manager.handle(request).unwrap();
    let passphrase = PASSPHRASE.to_owned();
    send(Request::new(&wa_api::CreateVault { passphrase }).unwrap());
    send(Request::new(&wa_api::LockVault).unwrap());
    fs::remove_dir_all(manager.paths.vault().join("devices")).unwrap();
    let old = PASSPHRASE.to_owned();
    send(Request::new(&wa_api::UnlockVault { passphrase: old }).unwrap());
    let path = phone.folder("Sync");
    send(Request::new(&ConnectFolder { path }).unwrap());
    let connected = asked.load(Ordering::SeqCst);
    assert!(connected > 2, "the round asked too");
    manager.lock().live = None;
    send(Request::new(&SyncNow).unwrap());
    let start = StartRekey {
        current: PASSPHRASE.to_owned(),
        new: "another synthetic passphrase".to_owned(),
    };
    send(Request::new(&start).unwrap());
    let reply = send(Request::new(&GetNewWords).unwrap());
    let words: Vec<String> = serde_json::from_value(reply).unwrap();
    let words = [1_u8, 2, 3].map(|at| (at, words[usize::from(at) - 1].clone()));
    let confirm = ConfirmNewWords {
        words: words.to_vec(),
    };
    send(Request::new(&confirm).unwrap());
    send(Request::new(&wa_api::LockVault).unwrap());
    let new = "another synthetic passphrase".to_owned();
    send(Request::new(&wa_api::UnlockVault { passphrase: new }).unwrap());
    send(Request::new(&SyncNow).unwrap());
    send(Request::new(&wa_api::RemoveOldVault).unwrap());
    send(Request::new(&wa_api::PrepareMove).unwrap());
    send(Request::new(&wa_api::CheckForget).unwrap());
    assert!(asked.load(Ordering::SeqCst) > connected);
}
