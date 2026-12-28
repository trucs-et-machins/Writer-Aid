//! The sealed inbox on synthetic vaults: sealing while locked, filing at the unlock, crashes,
//! damaged and forged files, the limit, and keys that cannot be used.

use std::fs;
use std::path::PathBuf;

use serde_json::json;
use wa_api::{
    ApiError, Capture, GetPage, GetSealedInbox, ListInbox, LockVault, PurgePage, SealCapture,
    StartRekey, TrashPage, UnlockVault,
};
use wa_domain::PageId;
use wa_vault::{InboxKey, fsx};

mod more;

use super::MAX_WAITING;
use super::files;
use crate::tests::{Device, PASSPHRASE, contains, files_under};

const CANARY: &str = "CANARY-SEALED-41c0 a thought written on a locked phone";

fn seal(device: &Device, text: &str) -> Result<wa_api::SealedInbox, ApiError> {
    device.ask(&SealCapture {
        text: text.to_owned(),
    })
}

fn unlock(device: &Device) {
    device
        .ask(&UnlockVault {
            passphrase: PASSPHRASE.to_owned(),
        })
        .unwrap();
}

fn inbox_titles(device: &Device) -> Vec<String> {
    device
        .ask(&ListInbox)
        .unwrap()
        .into_iter()
        .map(|capture| capture.title)
        .collect()
}

fn inbox_dir(device: &Device) -> PathBuf {
    device.manager.paths.inbox()
}

fn waiting_files(device: &Device) -> Vec<PathBuf> {
    files::captures(&inbox_dir(device))
        .unwrap()
        .into_iter()
        .map(|waiting| waiting.path)
        .collect()
}

/// A locked device with one capture sealed while locked.
fn locked_with_one(text: &str) -> Device {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    seal(&device, text).unwrap();
    device
}

/// Seals `text` as capture `id` with the device's own public key, as a forger would.
fn forge(device: &Device, id: &PageId, text: &str) {
    let key_file = fs::read(device.manager.paths.inbox_key()).unwrap();
    let key = InboxKey::from_bytes(&key_file).unwrap();
    let payload = serde_json::to_vec(&json!({"text": text, "at": 0, "extra": {}})).unwrap();
    let sealed = key.seal(id, &payload).unwrap();
    fs::create_dir_all(inbox_dir(device)).unwrap();
    fsx::write_atomic(&inbox_dir(device).join(files::name_of(id)), &sealed).unwrap();
}

#[test]
fn a_capture_sealed_while_locked_is_filed_at_the_unlock() {
    let device = locked_with_one(CANARY);
    let waiting = device.ask(&GetSealedInbox).unwrap();
    assert_eq!(
        (waiting.ready, waiting.waiting),
        (true, 1),
        "sealed and waiting"
    );
    for (path, bytes) in files_under(device.dir.path()) {
        assert!(
            !contains(&bytes, CANARY.as_bytes()),
            "plain text: {}",
            path.display()
        );
    }
    unlock(&device);
    assert!(
        inbox_titles(&device)
            .iter()
            .any(|title| CANARY.starts_with(title.as_str()))
    );
    assert!(
        waiting_files(&device).is_empty(),
        "the file is gone once filed"
    );
    assert_eq!(device.ask(&GetSealedInbox).unwrap().waiting, 0);
}

#[test]
fn a_capture_seals_at_once_while_unlocked_and_is_filed() {
    let (device, _words) = Device::created();
    let report = seal(&device, CANARY).unwrap();
    assert_eq!(
        (report.waiting, report.unreadable),
        (0, 0),
        "filed, nothing waits"
    );
    assert!(
        inbox_titles(&device)
            .iter()
            .any(|title| CANARY.starts_with(title.as_str()))
    );
}

#[test]
fn a_crash_after_filing_files_the_capture_once() {
    let device = locked_with_one(CANARY);
    let before = waiting_files(&device);
    let saved = fs::read(&before[0]).unwrap();
    unlock(&device);
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&before[0], &saved).unwrap();
    unlock(&device);
    let copies = inbox_titles(&device)
        .iter()
        .filter(|title| CANARY.starts_with(title.as_str()))
        .count();
    assert_eq!(copies, 1, "filed once");
    assert!(waiting_files(&device).is_empty(), "file deleted again");
}

#[test]
fn a_damaged_capture_stays_and_counts_as_unreadable() {
    let device = locked_with_one(CANARY);
    let file = waiting_files(&device).remove(0);
    fsx::write_atomic(&file, b"not a capture at all").unwrap();
    unlock(&device);
    let report = device.ask(&GetSealedInbox).unwrap();
    assert_eq!(
        (report.waiting, report.unreadable),
        (0, 1),
        "kept, and counted once"
    );
    assert!(file.is_file(), "never deleted");
    assert!(
        !inbox_titles(&device)
            .iter()
            .any(|title| CANARY.starts_with(title.as_str()))
    );
}

#[test]
fn a_forged_capture_with_an_existing_page_id_changes_nothing() {
    let (device, _words) = Device::created();
    let page = device
        .ask(&Capture {
            text: "original".to_owned(),
        })
        .unwrap();
    let before = device.ask(&GetPage { id: page }).unwrap().page.body;
    device.ask(&LockVault).unwrap();
    forge(&device, &page, "forged text");
    unlock(&device);
    assert_eq!(
        device.ask(&GetPage { id: page }).unwrap().page.body,
        before,
        "page unchanged"
    );
    assert!(waiting_files(&device).is_empty(), "the forgery is deleted");
}

#[test]
fn a_forged_capture_with_a_purged_page_id_changes_nothing() {
    let (device, _words) = Device::created();
    let page = device
        .ask(&Capture {
            text: "gone soon".to_owned(),
        })
        .unwrap();
    device.ask(&TrashPage { id: page }).unwrap();
    device
        .ask(&PurgePage {
            id: page,
            seen: None,
        })
        .unwrap();
    device.ask(&LockVault).unwrap();
    forge(&device, &page, "forged after purge");
    unlock(&device);
    assert!(device.ask(&GetPage { id: page }).is_err(), "still purged");
    assert!(
        !inbox_titles(&device)
            .iter()
            .any(|title| title.contains("forged"))
    );
}

#[test]
fn the_inbox_refuses_the_501st_waiting_capture() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    for n in 0..MAX_WAITING {
        seal(&device, &format!("capture {n}")).unwrap();
    }
    let full = seal(&device, "one too many").unwrap_err();
    assert!(matches!(full, ApiError::Invalid(_)), "refused: {full:?}");
    assert_eq!(waiting_files(&device).len(), MAX_WAITING, "nothing dropped");
}

#[test]
fn locked_without_a_key_file_refuses_and_keeps_nothing() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    fs::remove_file(device.manager.paths.inbox_key()).unwrap();
    assert!(
        matches!(seal(&device, CANARY), Err(ApiError::Locked)),
        "locked"
    );
    assert!(!device.ask(&GetSealedInbox).unwrap().ready, "not ready");
    assert!(waiting_files(&device).is_empty(), "nothing written");
}
