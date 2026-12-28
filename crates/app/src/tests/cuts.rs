//! The darlings jar on disk (ADR 0037): sealed, never synced, whole after a lock, a crash, a
//! damaged file or a full disk.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;
use wa_api::{
    CheckForget, ConnectFolder, CutEntry, CutList, CutNews, EmptyCuts, FORGET_WORD, ForgetVault,
    GetSettings, ListCuts, LockVault, RecoverVault, SaveBody, Saved, SetSettings, SyncNow,
};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::join::{body, save, unlock};
use super::lineage::PAGE;
use super::{Device, PASSPHRASE, contains, files_under};
use crate::cuts::files::folder;
use crate::fence::Fence;

const DAY_MS: i64 = 86_400_000;

/// A made-up passage of 60 words, each starting with `name`.
pub(super) fn passage(name: &str) -> String {
    let words: Vec<String> = (0..60).map(|at| format!("{name}{at}")).collect();
    words.join(" ")
}

/// Writes the passage `name` at the end of the page, then cuts it; what that save answered.
pub(super) fn cut(device: &Device, name: &str) -> Saved {
    let id = demo_page_id(PAGE);
    let body = body(device, PAGE);
    let base = format!("{body}\n\n{}", passage(name));
    save(device, PAGE, &base);
    device.ask(&SaveBody { id, body, base }).unwrap()
}

pub(super) fn list(device: &Device) -> CutList {
    device.ask(&ListCuts).unwrap()
}

/// The texts in the jar, sorted.
pub(super) fn texts(device: &Device) -> Vec<String> {
    let mut found: Vec<String> = list(device).cuts.into_iter().map(|cut| cut.text).collect();
    found.sort();
    found
}

/// Every cut file under the device's folder, in any slot.
pub(super) fn cut_files(device: &Device) -> Vec<PathBuf> {
    let all = files_under(device.dir.path()).into_iter();
    all.map(|(path, _bytes)| path)
        .filter(|path| path.extension().is_some_and(|ext| ext == "cut"))
        .collect()
}

fn the_cut(device: &Device) -> CutEntry {
    list(device).cuts.remove(0)
}

#[test]
fn a_cut_made_right_before_a_lock_is_there_after_a_restart() {
    let (device, _words) = Device::created();
    assert_eq!(cut(&device, "Gull").cut, Some(CutNews::Kept));
    device.ask(&LockVault).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(texts(&device), [passage("Gull")]);
    assert_eq!(the_cut(&device).days_left, 90);
}

#[test]
fn a_cut_is_sealed_never_synced_and_leaves_the_vault_folder_as_it_was() {
    let (device, _words) = Device::created();
    let remote = TempDir::new().unwrap();
    let path = remote.path().to_str().unwrap().to_owned();
    device.ask(&ConnectFolder { path }).unwrap();
    save(&device, PAGE, &format!("{} More.", body(&device, PAGE)));
    device.ask(&SyncNow).unwrap();
    device.ask(&SyncNow).unwrap();
    let names = || -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = files_under(&device.vault_dir())
            .into_iter()
            .map(|(file, _bytes)| file)
            .collect();
        all.sort();
        all
    };
    let before = names();
    cut(&device, "Zqxcut");
    device.ask(&SyncNow).unwrap();
    assert_eq!(names(), before, "no new file in the vault");
    let all = files_under(device.dir.path());
    for (file, bytes) in all.iter().chain(&files_under(remote.path())) {
        assert!(!contains(bytes, b"Zqxcut"), "{}", file.display());
    }
    assert_eq!(cut_files(&device).len(), 1, "on this device");
    let there = files_under(remote.path());
    let sent = |(file, _bytes): &(PathBuf, Vec<u8>)| file.to_string_lossy().contains("cut");
    assert!(!there.iter().any(sent), "nothing of the jar in the place");
    let waiting = device.ask(&SyncNow).unwrap().pending;
    device.ask(&EmptyCuts).unwrap();
    let after = device
        .ask(&wa_api::GetSession)
        .unwrap()
        .sync
        .unwrap()
        .pending;
    assert_eq!(waiting, after, "nothing to send");
}

#[test]
fn a_damaged_file_stays_until_the_jar_is_emptied() {
    let (device, _words) = Device::created();
    cut(&device, "Gull");
    let damaged = cut_files(&device).remove(0);
    fsx::write_atomic(&damaged, b"damaged").unwrap();
    cut(&device, "Tern");
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(texts(&device), [passage("Tern")], "the other one");
    assert_eq!(list(&device).unreadable, 1);
    assert_eq!(fs::read(&damaged).unwrap(), b"damaged", "untouched");
    device.ask(&EmptyCuts).unwrap();
    assert_eq!(cut_files(&device).len(), 0, "gone when asked");
    assert_eq!(list(&device), CutList::default());
}

#[test]
fn a_cut_put_back_leaves_no_file() {
    let (device, _words) = Device::created();
    cut(&device, "Gull");
    let back = format!("{}\n\n{}", body(&device, PAGE), passage("Gull"));
    save(&device, PAGE, &back);
    assert_eq!(cut_files(&device).len(), 0);
}

#[test]
fn ninety_days_of_use_pass_whatever_the_clock_says() {
    let (device, _words) = Device::created();
    cut(&device, "Gull");
    device.manager.clock.advance(4000 * DAY_MS);
    crate::cuts::tick(&device.manager);
    assert_eq!(the_cut(&device).days_left, 89, "years ahead: one day");
    for _ in 0..88 {
        device.manager.clock.advance(DAY_MS);
        crate::cuts::tick(&device.manager);
    }
    assert_eq!(the_cut(&device).days_left, 1, "the last day");
    device.ask(&LockVault).unwrap();
    device.manager.clock.advance(DAY_MS);
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(texts(&device).len(), 0, "over at an unlock");
    assert_eq!(cut_files(&device).len(), 0, "and its file");
}

#[test]
fn a_damaged_count_of_days_lets_go_of_nothing() {
    let (device, _words) = Device::created();
    cut(&device, "Gull");
    for _ in 0..50 {
        device.manager.clock.advance(DAY_MS);
        crate::cuts::tick(&device.manager);
    }
    cut(&device, "Tern");
    let days = folder(&device.manager.paths).join("days.sealed");
    fsx::write_atomic(&days, b"damaged").unwrap();
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    let left: Vec<u32> = list(&device).cuts.iter().map(|cut| cut.days_left).collect();
    assert_eq!(left, [90, 40], "it goes on from the newest cut");
}

#[test]
fn a_jar_that_cannot_be_written_never_stops_the_page() {
    let (device, _words) = Device::created();
    let jar = folder(&device.manager.paths);
    fs::remove_dir_all(&jar).unwrap();
    fsx::write_atomic(&jar, b"in the way").unwrap();
    assert_eq!(cut(&device, "Gull").cut, Some(CutNews::Failed));
    let now = body(&device, PAGE);
    assert!(!now.contains("Gull"), "saved all the same");
}

#[test]
fn turned_off_it_stays_off() {
    let (device, _words) = Device::created();
    let mut settings = device.ask(&GetSettings).unwrap();
    assert!(settings.cuts.keep, "on by default");
    settings.cuts.keep = false;
    device.ask(&SetSettings { settings }).unwrap();
    assert_eq!(cut(&device, "Gull").cut, None, "at once");
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(cut(&device, "Tern").cut, None, "after a restart");
    assert_eq!(cut_files(&device).len(), 0);
}

#[test]
fn a_recovery_keeps_the_jar_and_forgetting_takes_it() {
    let (device, words) = Device::created();
    cut(&device, "Gull");
    device.ask(&LockVault).unwrap();
    let new = "another synthetic passphrase here".to_owned();
    let call = RecoverVault {
        phrase: words,
        new_passphrase: new,
    };
    device.ask(&call).unwrap();
    assert_eq!(texts(&device), [passage("Gull")]);
    assert_eq!(
        device.ask(&CheckForget).unwrap().cuts,
        1,
        "the writer is told"
    );
    let forget = ForgetVault {
        confirm: FORGET_WORD.to_owned(),
        lose_unsynced: true,
    };
    device.ask(&forget).unwrap();
    assert_eq!(cut_files(&device).len(), 0);
}
