//! Damaged files and what is newest (WB-72, ADR 0031): text in memory and purges are never
//! replaced by what an older folder holds, and an older version comes back only once said.

use wa_api::{
    ApiError, ConfirmRemoveOldVault, GetPage, LockVault, LostKind, PurgePage, RemoveOldRefusal,
    RemoveOldVault, TrashPage,
};
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::super::join::{body, save, unlock};
use super::super::lineage::PAGE;
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::left_out::{TEXT, alone, page_file};
use super::second::start_again;
use super::{NEW, sync};

const LATER: &str = "A whole new chapter written after the passphrase change.";

#[test]
fn removal_never_replaces_newer_text_in_memory_by_the_old_generation() {
    let device = alone();
    start(&device).unwrap();
    confirm(&device);
    save(&device, PAGE, LATER);
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    assert_eq!(body(&device, PAGE), LATER, "still in memory");
    device.ask(&RemoveOldVault).unwrap();
    assert_eq!(body(&device, PAGE), LATER, "must not go back to old text");
}

#[test]
fn removal_never_undoes_a_purge() {
    let device = alone();
    start(&device).unwrap();
    confirm(&device);
    let id = demo_page_id(PAGE);
    device.ask(&TrashPage { id }).unwrap();
    device.ask(&PurgePage { id, seen: None }).unwrap();
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    device.ask(&RemoveOldVault).unwrap();
    assert!(device.ask(&GetPage { id }).is_err(), "purged for good");
}

/// The newest version is damaged, an older generation still opens: the writer hears of it, and
/// only then does the older text come back.
#[test]
fn an_older_version_comes_back_only_once_the_writer_agreed() {
    let device = alone();
    start(&device).unwrap();
    confirm(&device);
    save(&device, PAGE, LATER);
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&device.vault_dir().join(page_file()), b"damaged").unwrap();
    unlock(&device, NEW).unwrap();
    assert_eq!(start_again(&device).unwrap().left_out.pages, 1);
    confirm(&device);
    let refused = device.ask(&RemoveOldVault).unwrap_err();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = refused else {
        panic!("said before anything goes: {refused:?}");
    };
    let listed: Vec<_> = images.iter().map(|it| (it.kind, it.older)).collect();
    assert_eq!(listed, [(LostKind::Page, true)]);
    let id = demo_page_id(PAGE);
    assert!(device.ask(&GetPage { id }).is_err(), "nothing done yet");
    let acknowledge = vec![images[0].id.clone()];
    let removed = device.ask(&ConfirmRemoveOldVault { acknowledge });
    assert!(!removed.unwrap().old_folder);
    assert_eq!(body(&device, PAGE), TEXT, "the older text");
}

/// The last round before the copy must not take the place's older version first.
#[test]
fn an_unsent_edit_survives_its_damaged_file() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    sync(&laptop, &cloud);
    save(&laptop, PAGE, LATER);
    fsx::write_atomic(&laptop.vault_dir().join(page_file()), b"damaged").unwrap();
    start(&laptop).unwrap();
    assert_eq!(body(&laptop, PAGE), LATER);
}
