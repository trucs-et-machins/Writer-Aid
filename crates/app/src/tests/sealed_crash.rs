//! A crash between filing a sealed capture and deleting its file (ADR 0030): the file comes
//! back, and the capture is never filed twice, nor does it return after a change.

use std::fs;
use std::path::PathBuf;

use wa_api::{ApiError, FileCapture, FileMode, GetPage, PurgePage, TrashPage};
use wa_domain::PageId;
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::join::{unlock, write};
use super::lineage::PAGE;
use super::sealed::{TEXT, captures, lock, seal, text_of, titles, waiting, was_files};
use super::{Device, PASSPHRASE};

/// A locked device with one sealed capture; its file and a copy of the file's bytes.
fn sealed_copy() -> (Device, PathBuf, Vec<u8>) {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, TEXT).unwrap();
    let files = was_files(&device);
    assert_eq!(files.len(), 1, "one sealed file");
    let bytes = fs::read(&files[0]).unwrap();
    (device, files[0].clone(), bytes)
}

/// Unlocks (which files the capture), applies `change`, puts the sealed file back, then locks
/// and unlocks again. Returns the device and the capture's id.
fn crash_then_relock(change: impl FnOnce(&Device, PageId)) -> (Device, PageId) {
    let (device, file, bytes) = sealed_copy();
    unlock(&device, PASSPHRASE).unwrap();
    let id = captures(&device)[0].id;
    assert!(!file.exists(), "filed and its file deleted");
    change(&device, id);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fsx::write_atomic(&file, &bytes).unwrap();
    lock(&device);
    unlock(&device, PASSPHRASE).unwrap();
    (device, id)
}

#[test]
fn a_capture_filed_before_a_crash_is_not_filed_again() {
    let (device, id) = crash_then_relock(|_, _| {});
    assert_eq!(titles(&device).len(), 1, "still one capture");
    assert_eq!(text_of(&device, id), TEXT);
    assert!(was_files(&device).is_empty(), "the file is deleted again");
    assert_eq!(waiting(&device).waiting, 0);
}

#[test]
fn an_edited_capture_does_not_come_back_and_the_edit_is_kept() {
    let (device, id) = crash_then_relock(|device, id| write(device, id, "Edited by hand."));
    assert_eq!(titles(&device).len(), 1, "one capture, not two");
    assert_eq!(text_of(&device, id), "Edited by hand.", "the edit is kept");
    assert!(was_files(&device).is_empty(), "no sealed file left");
}

#[test]
fn a_trashed_capture_does_not_come_back() {
    let (device, _id) = crash_then_relock(|device, id| {
        device.ask(&TrashPage { id }).unwrap();
    });
    assert!(captures(&device).is_empty(), "still in the trash");
    assert!(was_files(&device).is_empty(), "no sealed file left");
}

#[test]
fn a_filed_capture_does_not_come_back_and_the_target_keeps_its_text_once() {
    let target = demo_page_id(PAGE);
    let (device, _id) = crash_then_relock(|device, id| {
        let filed = FileCapture {
            capture: id,
            target,
            mode: FileMode::Append,
        };
        device.ask(&filed).unwrap();
    });
    assert!(
        captures(&device).is_empty(),
        "filed captures are not listed"
    );
    let body = text_of(&device, target);
    assert_eq!(
        body.matches(TEXT).count(),
        1,
        "the text is in the page once"
    );
    assert!(was_files(&device).is_empty(), "no sealed file left");
}

#[test]
fn a_purged_capture_does_not_come_back() {
    let (device, id) = crash_then_relock(|device, id| {
        device.ask(&TrashPage { id }).unwrap();
        device.ask(&PurgePage { id, seen: None }).unwrap();
    });
    assert!(captures(&device).is_empty(), "not in the inbox");
    let gone = device.ask(&GetPage { id });
    assert_eq!(gone.err(), Some(ApiError::NotFound), "purged for good");
    assert!(was_files(&device).is_empty(), "no sealed file left");
}
