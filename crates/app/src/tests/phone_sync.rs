//! Sync through a folder of a phone: access taken away and given back, the folder or card
//! gone, the phone silent. Nothing may look synced or lost because of any of these.

use std::fs;
use std::path::{Path, PathBuf};

use wa_api::{
    CheckForget, ConnectFolder, LockVault, PrepareMove, StartRekey, StorageAccess, SyncNow,
    SyncPhase, SyncProblem, SyncStatus,
};

use super::join::{save, unlock};
use super::phone_fake::{Phone, text};
use super::{Device, PASSPHRASE, files_under};

/// A vault on a phone, synced into a new folder of it.
fn synced(phone: &Phone) -> (Device, PathBuf) {
    let (device, _words) = Device::created();
    phone.hand_to(&device);
    let path = phone.folder("Sync/Book");
    let status = connect(&device, &path);
    assert_eq!((status.phase, status.pending), (SyncPhase::Idle, 0));
    (device, PathBuf::from(path))
}

fn connect(device: &Device, path: &str) -> SyncStatus {
    let path = path.to_owned();
    device.ask(&ConnectFolder { path }).unwrap()
}

fn sync(device: &Device) -> SyncStatus {
    device.ask(&SyncNow).unwrap()
}

/// What both sides hold.
fn both(device: &Device, place: &Path) -> impl PartialEq + use<> {
    let sorted = |dir: &Path| {
        let mut files = files_under(dir);
        files.sort();
        files
    };
    (sorted(&device.vault_dir()), sorted(place))
}

fn assert_no_access(status: &SyncStatus, before: &SyncStatus) {
    assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
    assert_eq!(status.problem, Some(SyncProblem::NoAccess), "{status:?}");
    assert_eq!(status.last_success, before.last_success, "not a success");
}

fn assert_clean(status: &SyncStatus) {
    assert_eq!(
        (&status.phase, status.problem, status.pending),
        (&SyncPhase::Idle, None, 0),
        "{status:?}"
    );
}

#[test]
fn connect_is_refused_before_anything_is_touched() {
    let phone = Phone::new();
    let (device, _words) = Device::created();
    phone.hand_to(&device);
    let path = phone.folder("Sync");
    let refused = |tried: &str, word: &str| {
        let tried = tried.to_owned();
        let why = device
            .ask(&ConnectFolder { path: tried })
            .unwrap_err()
            .to_string();
        assert!(why.contains(word), "{why}");
        assert!(!why.contains(&text(device.dir.path())), "no paths: {why}");
    };
    phone.set(StorageAccess::Off);
    refused(&path, "access is off");
    phone.set(StorageAccess::TooOld);
    refused(&path, "Android 11");
    phone.silence(true);
    refused(&path, "did not answer");
    phone.silence(false);
    phone.set(StorageAccess::On);
    refused(&text(&phone.own()), "not the whole storage");
    refused(&phone.folder("Android"), "not the whole storage");
    refused(&phone.folder(".hidden"), "cannot be used");
    refused(&phone.folder("Android/data/x"), "cannot be used");
    let outside = tempfile::tempdir().unwrap();
    refused(&text(outside.path()), "cannot be used");
    refused(&format!("{path}/gone"), "does not exist");
    assert!(files_under(Path::new(&path)).is_empty(), "nothing written");
    assert!(!device.manager.paths.remote().exists(), "nothing saved");
}

#[test]
fn a_revoked_permission_stops_sync_with_nothing_changed_on_either_side() {
    let phone = Phone::new();
    let (device, place) = synced(&phone);
    wa_vault::fsx::write_atomic(&place.join("v2/pages/other.wa"), b"another device's").unwrap();
    let before = sync(&device);
    save(&device, "s_lamp", "Written while access was off.");
    phone.set(StorageAccess::Off);
    fs::rename(
        place.join("v2/pages/other.wa"),
        phone.own().join("hidden-by-android"),
    )
    .unwrap();
    let held = both(&device, &place);
    let stopped = sync(&device);
    assert_no_access(&stopped, &before);
    assert!(stopped.pending > 0, "{stopped:?}");
    assert!(both(&device, &place) == held, "nothing changed");
    assert!(
        !format!("{stopped:?}").contains(&text(&phone.own())),
        "no paths"
    );
    assert!(device.ask(&CheckForget).unwrap().unsynced > 0, "not synced");
    assert!(!device.ask(&PrepareMove).unwrap().reached, "not reached");
    let start = StartRekey {
        current: PASSPHRASE.to_owned(),
        new: "another synthetic passphrase".to_owned(),
    };
    assert!(device.ask(&start).is_err(), "no re-key without a full send");
    fs::rename(
        phone.own().join("hidden-by-android"),
        place.join("v2/pages/other.wa"),
    )
    .unwrap();
    phone.set(StorageAccess::On);
    assert_eq!(sync(&device).problem, None, "it recovers by itself");
}

#[test]
fn a_permission_revoked_during_a_round_never_passes_for_a_good_round() {
    let mut stopped = 0;
    for answers in 0..8 {
        let phone = Phone::new();
        let (device, _place) = synced(&phone);
        let before = sync(&device);
        save(&device, "s_lamp", "A synthetic line.");
        phone.revoke_after(answers);
        let status = sync(&device);
        if status.problem.is_some() {
            stopped += 1;
            assert_no_access(&status, &before);
        } else {
            assert_clean(&status);
        }
        phone.set(StorageAccess::On);
        assert_clean(&sync(&device));
    }
    assert!(stopped >= 3, "revocations fell inside rounds: {stopped}");
}

#[test]
fn a_revocation_while_locked_keeps_the_writes_waiting() {
    let phone = Phone::new();
    let (device, place) = synced(&phone);
    let before = sync(&device);
    save(&device, "s_lamp", "Locked before it left.");
    device.ask(&LockVault).unwrap();
    phone.set(StorageAccess::Off);
    let held = both(&device, &place);
    let stopped = sync(&device);
    assert_no_access(&stopped, &before);
    assert!(stopped.pending > 0, "{stopped:?}");
    assert!(both(&device, &place) == held, "nothing changed");
    phone.set(StorageAccess::On);
    let back = sync(&device);
    assert_eq!(
        (&back.phase, back.problem),
        (&SyncPhase::Idle, None),
        "{back:?}"
    );
    assert!(back.last_success > before.last_success, "{back:?}");
    unlock(&device, PASSPHRASE).unwrap();
}

#[test]
fn a_silent_phone_is_offline_and_never_synced() {
    let phone = Phone::new();
    let (device, place) = synced(&phone);
    let before = sync(&device);
    save(&device, "s_lamp", "Waiting.");
    let held = both(&device, &place);
    phone.silence(true);
    let quiet = sync(&device);
    assert_eq!((&quiet.phase, quiet.problem), (&SyncPhase::Offline, None));
    assert_eq!(quiet.last_success, before.last_success);
    assert!(quiet.pending > 0 && both(&device, &place) == held);
    phone.silence(false);
    assert_clean(&sync(&device));
}

#[test]
fn a_missing_folder_stops_the_round() {
    let phone = Phone::new();
    let (device, place) = synced(&phone);
    fs::rename(&place, phone.own().join("elsewhere")).unwrap();
    let gone = sync(&device);
    assert_eq!(gone.problem, Some(SyncProblem::LocationMissing), "{gone:?}");
    assert!(!place.exists(), "not made again");
}

#[test]
fn a_card_taken_out_stops_the_round_until_it_is_back() {
    let phone = Phone::new();
    let (device, _words) = Device::created();
    phone.hand_to(&device);
    phone.card_in(true);
    let path = text(&phone.card());
    assert_clean(&connect(&device, &path));
    let held = both(&device, &phone.card());
    phone.card_in(false);
    let gone = sync(&device);
    assert_eq!(gone.problem, Some(SyncProblem::LocationMissing), "{gone:?}");
    assert!(!phone.card().exists(), "not made again");
    assert!(
        device.ask(&ConnectFolder { path }).is_err(),
        "nor connected"
    );
    phone.card_in(true);
    assert_clean(&sync(&device));
    assert!(both(&device, &phone.card()) == held, "as it was");
}
