//! The sealed inbox key file (ADR 0030): restored at the next unlock, and captures sealed to a
//! key this vault no longer has are kept. Recovery and a passphrase change keep the key.

use std::fs;

use wa_api::{ApiError, ChangePassphrase, RecoverVault};
use wa_vault::fsx;

use super::join::unlock;
use super::lineage::{pair, settle};
use super::rekey::{NEW, relock, sync};
use super::remote::Cloud;
use super::sealed::{TEXT, key_file, lock, seal, seal_next, titles, waiting, was_files};
use super::sealed_rekey::rekey_here;
use super::{Device, PASSPHRASE};

const AFTER_RECOVERY: &str = "synthetic passphrase after the recovery";
const LAPTOP: &str = "synthetic passphrase chosen on the laptop";

#[test]
fn a_missing_key_file_is_written_again_at_the_next_unlock() {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, "First").unwrap();
    seal_next(&device, "Second").unwrap();
    let key = fs::read(key_file(&device)).unwrap();
    fs::remove_file(key_file(&device)).unwrap();
    assert!(!waiting(&device).ready, "no key file, not ready");
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        fs::read(key_file(&device)).unwrap(),
        key,
        "the same key again"
    );
    assert_eq!(titles(&device), ["Second", "First"]);
    assert_eq!(waiting(&device).waiting, 0);
}

/// Seals one capture, damages the key file with `damage`, then unlocks.
fn key_damaged(damage: impl FnOnce(&[u8]) -> Vec<u8>) {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, "Kept").unwrap();
    let key = fs::read(key_file(&device)).unwrap();
    fsx::write_atomic(&key_file(&device), &damage(&key)).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        fs::read(key_file(&device)).unwrap(),
        key,
        "the right key again"
    );
    assert_eq!(titles(&device), ["Kept"]);
    assert_eq!(waiting(&device).waiting, 0);
}

#[test]
fn a_truncated_key_file_is_restored_at_the_next_unlock() {
    key_damaged(|key| key[..key.len() / 2].to_vec());
}

#[test]
fn a_garbage_key_file_is_restored_at_the_next_unlock() {
    key_damaged(|key| vec![0xA5; key.len()]);
}

/// A locked device with one capture of its own, its key file's bytes and another vault's.
fn with_foreign_key() -> (Device, Vec<u8>, Vec<u8>) {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, "Own capture").unwrap();
    let own = fs::read(key_file(&device)).unwrap();
    let (other, _other_words) = Device::created();
    let foreign = fs::read(key_file(&other)).unwrap();
    (device, own, foreign)
}

/// Unlocks: the right key file is back, and only the device's own capture is filed.
fn own_key_returns(device: &Device, own: &[u8]) {
    unlock(device, PASSPHRASE).unwrap();
    let key = fs::read(key_file(device)).unwrap();
    assert_eq!(key, own, "the right key again");
    assert_eq!(titles(device), ["Own capture"], "only what opens is filed");
}

#[test]
fn a_key_file_of_another_vault_never_seals() {
    let (device, own, foreign) = with_foreign_key();
    fsx::write_atomic(&key_file(&device), &foreign).unwrap();
    assert!(!waiting(&device).ready, "another vault's key is no key");
    assert_eq!(seal_next(&device, "Refused"), Err(ApiError::Locked));
    own_key_returns(&device, &own);
    assert!(was_files(&device).is_empty(), "nothing was sealed to it");
}

#[test]
fn captures_sealed_to_a_replaced_key_are_kept_and_counted() {
    let (device, own, foreign) = with_foreign_key();
    let split = own.len() - 32;
    let forged = [&own[..split], &foreign[split..]].concat();
    fsx::write_atomic(&key_file(&device), &forged).unwrap();
    seal_next(&device, "Sealed to a replaced key").unwrap();
    own_key_returns(&device, &own);
    assert_eq!(was_files(&device).len(), 1, "the other capture is kept");
    assert_eq!(waiting(&device).unreadable, 1, "and counted");
}

#[test]
fn recovery_with_the_24_words_files_the_waiting_captures() {
    let (device, words) = Device::created();
    lock(&device);
    seal(&device, TEXT).unwrap();
    let key = fs::read(key_file(&device)).unwrap();
    device
        .ask(&RecoverVault {
            phrase: words,
            new_passphrase: AFTER_RECOVERY.to_owned(),
        })
        .unwrap();
    assert_eq!(titles(&device).len(), 1, "filed by the recovery");
    assert!(was_files(&device).is_empty(), "no sealed file left");
    assert_eq!(
        fs::read(key_file(&device)).unwrap(),
        key,
        "same key after recovery"
    );
    assert_eq!(waiting(&device).waiting, 0);
}

#[test]
fn waiting_captures_survive_a_passphrase_change_made_on_another_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    rekey_here(&laptop);
    sync(&phone, &cloud);
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    lock(&phone);
    seal(&phone, "Waiting while the passphrase changes").unwrap();
    laptop
        .ask(&ChangePassphrase {
            current: NEW.to_owned(),
            new: LAPTOP.to_owned(),
        })
        .unwrap();
    sync(&laptop, &cloud);
    relock(&phone, NEW).unwrap();
    assert_eq!(titles(&phone), ["Waiting while the passphrase changes"]);
    assert!(was_files(&phone).is_empty(), "no sealed file left");
}
