//! Damaged files and a re-key (WB-72): they never stop it, nothing is dropped in silence, and
//! what any copy still holds comes back under its own id.

use std::fs;

use wa_api::{
    ApiError, ConfirmRemoveOldVault, LeftOut, LostKind, RemoveOldRefusal, RemoveOldVault, SyncNow,
};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::super::Device;
use super::super::join::{body, save, unlock};
use super::super::lineage::PAGE;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::{NEW, sync};

const TEXT: &str = "A synthetic page that must not go missing.";

/// The vault path of the page the tests damage.
fn page_file() -> String {
    format!("pages/{}.wa", demo_page_id(PAGE))
}

/// Overwrites the page's file in `device`'s vault while it is locked, and opens it again.
fn damage_locked(device: &Device) {
    device.ask(&wa_api::LockVault).unwrap();
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    unlock(device, crate::tests::PASSPHRASE).unwrap();
}

/// A device alone, with the page saved; the demo's own devices, which never follow, are gone.
fn alone() -> Device {
    let (device, _words) = Device::created();
    device.ask(&wa_api::LockVault).unwrap();
    fs::remove_dir_all(device.vault_dir().join("devices")).unwrap();
    unlock(&device, crate::tests::PASSPHRASE).unwrap();
    save(&device, PAGE, TEXT);
    device
}

#[test]
fn a_damaged_page_never_stops_a_rekey_and_is_counted_and_listed_before_removal() {
    let device = alone();
    damage_locked(&device);
    let done = start(&device).unwrap();
    let one_page = LeftOut {
        pages: 1,
        ..LeftOut::default()
    };
    assert_eq!(done.left_out, one_page, "the reply says so");
    confirm(&device);
    let old = device.manager.paths.older()[0].vault().join(page_file());
    let refused = device.ask(&RemoveOldVault).unwrap_err();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = refused else {
        panic!("a lost page is listed: {refused:?}");
    };
    assert_eq!(images.len(), 1, "{images:?}");
    assert_eq!(images[0].kind, LostKind::Page);
    assert_eq!(images[0].id, demo_page_id(PAGE).to_string());
    assert_eq!(fs::read(&old).unwrap(), b"damaged", "its file stays");
    let removed = device.ask(&ConfirmRemoveOldVault {
        acknowledge: vec![images[0].id.clone()],
    });
    assert!(!removed.unwrap().old_folder, "gone once confirmed");
}

#[test]
fn a_page_damaged_while_open_is_written_again_and_comes_along() {
    let device = alone();
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    let done = start(&device).unwrap();
    assert_eq!(done.left_out, LeftOut::default(), "nothing left out");
    assert_eq!(body(&device, PAGE), TEXT, "the text in memory was saved");
    confirm(&device);
    assert!(!device.ask(&RemoveOldVault).unwrap().old_folder);
}

#[test]
fn a_page_damaged_here_and_whole_in_the_place_is_repaired_before_the_copy() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    laptop.ask(&SyncNow).unwrap();
    damage_locked(&laptop);
    laptop.manager.lock().live = Some(Box::new(cloud));
    lock_others(&laptop, &[&phone, &tablet]);
    let done = start(&laptop).unwrap();
    assert_eq!(done.left_out, LeftOut::default());
    assert_eq!(body(&laptop, PAGE), TEXT);
}

/// Laptop and place both lost the page; the phone still has it whole.
#[test]
fn a_page_only_another_device_still_holds_comes_back_as_itself() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    lock_others(&laptop, &[&phone, &tablet]);
    cloud.store(&page_file(), b"damaged");
    damage_locked(&laptop);
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    let done = start(&laptop).unwrap();
    assert_eq!(done.left_out.pages, 1);
    confirm(&laptop);
    for device in [&phone, &tablet] {
        sync(device, &cloud);
        unlock(device, NEW).unwrap();
        sync(device, &cloud);
        sync(device, &cloud);
    }
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    for device in [&phone, &tablet, &laptop] {
        assert_eq!(body(device, PAGE), TEXT, "under its own id");
        assert_eq!(
            super::count(device, TEXT),
            1,
            "once, with no copy beside it"
        );
    }
    assert!(!laptop.ask(&RemoveOldVault).unwrap().old_folder, "not lost");
}

#[test]
fn removal_brings_back_a_page_only_the_old_folder_still_opens() {
    let device = alone();
    start(&device).unwrap();
    confirm(&device);
    let new = device.vault_dir().join(page_file());
    fsx::write_atomic(&new, b"damaged").unwrap();
    assert!(!device.ask(&RemoveOldVault).unwrap().old_folder);
    device.ask(&wa_api::LockVault).unwrap();
    unlock(&device, NEW).unwrap();
    assert_eq!(body(&device, PAGE), TEXT, "read from the older folder");
}

#[test]
fn every_other_damaged_record_is_counted_as_other() {
    let device = alone();
    device.ask(&wa_api::LockVault).unwrap();
    let marks = device.vault_dir().join("marks");
    let mark = fs::read_dir(marks).unwrap().next().unwrap().unwrap().path();
    fsx::write_atomic(&mark, b"damaged").unwrap();
    unlock(&device, crate::tests::PASSPHRASE).unwrap();
    let done = start(&device).unwrap();
    assert_eq!((done.left_out.pages, done.left_out.other), (0, 1));
}
