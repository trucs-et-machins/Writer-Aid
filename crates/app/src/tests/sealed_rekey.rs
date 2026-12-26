//! Sealed captures across a re-key (ADR 0020): one made on another device and followed here,
//! and one made on this device. Captures wait in the slot they were sealed to and are filed
//! by the unlock that opens that slot, whichever passphrase it uses, without duplicates.

use wa_api::{ConfirmNewWords, GetNewWords, LockVault, StartRekey};

use super::join::unlock;
use super::lineage::{pair, settle};
use super::rekey::{NEW, rekey_place, relock, sync};
use super::remote::Cloud;
use super::sealed::{TEXT, lock, seal, titles, waiting};
use super::{Device, PASSPHRASE, files_under};

/// Re-keys `device` (the new passphrase is [`NEW`]) and confirms the words, as its owner does.
pub(super) fn rekey_here(device: &Device) {
    device
        .ask(&StartRekey {
            current: PASSPHRASE.to_owned(),
            new: NEW.to_owned(),
        })
        .unwrap();
    let words = device.ask(&GetNewWords).unwrap();
    let pick = [2_u8, 11, 24].map(|at| (at, words[usize::from(at) - 1].clone()));
    device
        .ask(&ConfirmNewWords {
            words: pick.to_vec(),
        })
        .unwrap();
}

/// Every sealed file anywhere under the device's folder, in the slot in use or an older one.
fn sealed_anywhere(device: &Device) -> usize {
    files_under(device.dir.path())
        .iter()
        .filter(|(path, _bytes)| path.extension().is_some_and(|ext| ext == "was"))
        .count()
}

/// A laptop and a phone, synced; the laptop re-keyed the place and the phone followed it,
/// then the phone is locked with two captures waiting in its old slot.
fn followed_with_waiting() -> (Cloud, Device) {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    rekey_place(&cloud, &laptop).publish(&cloud);
    sync(&phone, &cloud);
    lock(&phone);
    seal(&phone, TEXT).unwrap();
    seal(&phone, "Second waiting").unwrap();
    assert_eq!(sealed_anywhere(&phone), 2, "both wait on disk");
    (cloud, phone)
}

#[test]
fn a_rekey_made_elsewhere_files_the_waiting_captures_with_the_new_passphrase() {
    let (_cloud, phone) = followed_with_waiting();
    relock(&phone, NEW).unwrap();
    assert_eq!(titles(&phone).len(), 2, "both filed");
    assert_eq!(sealed_anywhere(&phone), 0, "none left in any slot");
    assert_eq!(waiting(&phone).waiting, 0);
}

#[test]
fn a_rekey_made_elsewhere_files_the_waiting_captures_with_the_old_passphrase_first() {
    let (cloud, phone) = followed_with_waiting();
    unlock(&phone, PASSPHRASE).unwrap();
    assert_eq!(titles(&phone).len(), 2, "filed by the old passphrase");
    phone.ask(&LockVault).unwrap();
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    assert_eq!(titles(&phone).len(), 2, "no duplicates after the new one");
    assert_eq!(sealed_anywhere(&phone), 0, "none left in any slot");
}

#[test]
fn captures_sealed_after_a_rekey_on_this_device_are_filed_by_the_new_passphrase() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    rekey_here(&laptop);
    lock(&laptop);
    seal(&laptop, TEXT).unwrap();
    relock(&laptop, NEW).unwrap();
    assert_eq!(titles(&laptop).len(), 1, "filed at the unlock");
    assert_eq!(sealed_anywhere(&laptop), 0, "none left in any slot");
}
