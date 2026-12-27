//! The sealed inbox (ADR 0030) through whole apps: a capture sealed while locked is filed once
//! at the next unlock with its exact text, and no readable text reaches a file meanwhile.
//! Helpers here are shared by the `sealed_*` files.

use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;

use wa_api::{
    ApiError, GetPage, GetSealedInbox, ListInbox, LockVault, PageSummary, SealCapture, SealedInbox,
    SessionState,
};
use wa_domain::PageId;

use super::join::unlock;
use super::{Device, PASSPHRASE, contains, files_under};
use crate::fence::Fence;

/// A text with Unicode, a line break, quotes and a canary that must reach no file.
pub(super) const TEXT: &str =
    "Zqxsealcanary título — 日本語 🙂\nsecond \"quoted\" line, 'single' \\ back\n\n  indented";
/// A word of [`TEXT`] that no file may hold.
pub(super) const CANARY: &str = "Zqxsealcanary";

/// The captures every new synthetic vault starts with.
const DEMO: [&str; 3] = [
    "Maren hums when she lies. use it.",
    "a glass that remembers rain it hasn't seen yet",
    "fog as a form of memory loss?",
];

/// The sealed-inbox folder, by its vault path under the local folder.
pub(super) fn inbox_dir(device: &Device) -> PathBuf {
    device.manager.paths.local().join("inbox")
}

/// The public key file of the sealed inbox.
pub(super) fn key_file(device: &Device) -> PathBuf {
    device.manager.paths.local().join("inbox-key")
}

/// The sealed capture files, by path, sorted.
pub(super) fn was_files(device: &Device) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(inbox_dir(device)) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension() == Some(OsStr::new("was")))
        .collect();
    files.sort();
    files
}

/// Locks the device.
pub(super) fn lock(device: &Device) {
    device.ask(&LockVault).unwrap();
}

/// Seals `text` now.
pub(super) fn seal(device: &Device, text: &str) -> Result<SealedInbox, ApiError> {
    device.ask(&SealCapture {
        text: text.to_owned(),
    })
}

/// Seals `text` a second after the last capture, so the order of captures is clear.
pub(super) fn seal_next(device: &Device, text: &str) -> Result<SealedInbox, ApiError> {
    device.manager.clock.advance(1_000);
    seal(device, text)
}

/// What `inbox.sealed` says now.
pub(super) fn waiting(device: &Device) -> SealedInbox {
    device.ask(&GetSealedInbox).unwrap()
}

/// The captures in the inbox but the demo world's own, newest first.
pub(super) fn captures(device: &Device) -> Vec<PageSummary> {
    let mut found = device.ask(&ListInbox).unwrap();
    found.retain(|capture| !DEMO.contains(&capture.title.as_str()));
    found
}

/// The titles of the captures in the inbox, newest first.
pub(super) fn titles(device: &Device) -> Vec<String> {
    captures(device).into_iter().map(|c| c.title).collect()
}

/// The text of the page `id`.
pub(super) fn text_of(device: &Device, id: PageId) -> String {
    device.ask(&GetPage { id }).unwrap().page.body
}

/// Asserts that no file under the device's folder holds the canary or the whole text.
pub(super) fn assert_no_text(device: &Device, when: &str) {
    let all = files_under(device.dir.path());
    assert!(all.len() > 10, "the device's files were all checked");
    for (file, bytes) in &all {
        for needle in [CANARY.as_bytes(), TEXT.as_bytes()] {
            assert!(
                !contains(bytes, needle),
                "{} holds text {when}",
                file.display()
            );
        }
    }
}

#[test]
fn a_capture_sealed_while_locked_is_filed_once_at_the_unlock() {
    let (device, _words) = Device::created();
    lock(&device);
    let before = device.manager.clock.now();
    let state = seal(&device, TEXT).unwrap();
    let after = device.manager.clock.now();
    assert_eq!(
        state,
        SealedInbox {
            ready: true,
            waiting: 1,
            unreadable: 0,
            damaged: 0,
        }
    );
    assert_eq!(was_files(&device).len(), 1, "one sealed file");
    unlock(&device, PASSPHRASE).unwrap();
    let inbox = captures(&device);
    assert_eq!(inbox.len(), 1, "exactly one capture");
    assert_eq!(inbox[0].title, TEXT.lines().next().unwrap());
    let view = device.ask(&GetPage { id: inbox[0].id }).unwrap();
    assert_eq!(view.page.body, TEXT, "the exact text");
    let created = view.page.meta.created;
    assert!(before <= created && created <= after, "created when sealed");
    assert!(was_files(&device).is_empty(), "the sealed file is gone");
    assert_eq!(
        waiting(&device),
        SealedInbox {
            ready: true,
            waiting: 0,
            unreadable: 0,
            damaged: 0,
        }
    );
}

#[test]
fn a_text_sealed_while_locked_is_in_no_file_before_or_after_the_unlock() {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, TEXT).unwrap();
    assert_no_text(&device, "while locked");
    unlock(&device, PASSPHRASE).unwrap();
    assert_no_text(&device, "after the unlock");
}

#[test]
fn several_captures_keep_their_order_across_a_restart_while_locked() {
    let (device, _words) = Device::created();
    lock(&device);
    for n in 0..3 {
        seal_next(&device, &format!("Order {n}")).unwrap();
    }
    let device = device.restart(Fence::Dev);
    assert_eq!(device.state(), SessionState::Locked, "still locked");
    assert_eq!(waiting(&device).waiting, 3, "all three survive the restart");
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(titles(&device), ["Order 2", "Order 1", "Order 0"]);
    assert!(was_files(&device).is_empty(), "every sealed file is gone");
}
