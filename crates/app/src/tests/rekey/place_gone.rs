//! A file damaged or gone in the new folder (ADR 0031): the place gets whole files back before
//! an old folder goes, and nothing refuses the removal for ever.

use std::fs;

use wa_api::{
    ApiError, ConfirmRemoveOldVault, DisconnectRemote, LockVault, RemoveOldRefusal, RemoveOldVault,
};
use wa_sync::FORMAT3_DIR;
use wa_vault::{Vault, fsx};

use super::super::Device;
use super::super::join::{body, save, unlock};
use super::super::lineage::PAGE;
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::left_out::{TEXT, alone, page_file};
use super::second::follow;
use super::{NEW, sync};
use crate::sync::rekeyed::generation;

const LATER: &str = "A whole new chapter written after the passphrase change.";

/// Where the page lives in the place's folder of the vault `device` uses.
fn place(device: &Device) -> String {
    let id = Vault::read_header(&device.vault_dir()).unwrap().vault_id();
    format!("{FORMAT3_DIR}/{}/{}", generation(id), page_file())
}

/// What a refused removal lists.
fn ids(err: ApiError) -> Vec<String> {
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) = err else {
        panic!("{err:?}");
    };
    images.into_iter().map(|image| image.id).collect()
}

#[test]
fn a_vanished_newer_file_is_not_replaced_by_older_text_in_silence() {
    let device = alone();
    start(&device).unwrap();
    confirm(&device);
    save(&device, PAGE, LATER);
    device.ask(&LockVault).unwrap();
    fs::remove_file(device.vault_dir().join(page_file())).unwrap();
    unlock(&device, NEW).unwrap();
    let acknowledge = ids(device.ask(&RemoveOldVault).unwrap_err());
    assert_eq!(acknowledge.len(), 1, "said first");
    device.ask(&ConfirmRemoveOldVault { acknowledge }).unwrap();
    assert_eq!(body(&device, PAGE), TEXT);
}

#[test]
fn the_places_last_whole_copy_never_goes_before_the_new_one_arrived() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    start(&laptop).unwrap();
    confirm(&laptop);
    for d in [&phone, &tablet] {
        follow(d, &cloud, NEW);
    }
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    laptop.ask(&LockVault).unwrap();
    fsx::write_atomic(&laptop.vault_dir().join(page_file()), b"damaged").unwrap();
    cloud.store_raw(&place(&laptop), b"damaged");
    unlock(&laptop, NEW).unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud.clone()));
    let acknowledge = ids(laptop.ask(&RemoveOldVault).unwrap_err());
    let first = laptop.ask(&ConfirmRemoveOldVault { acknowledge });
    assert!(first.is_err(), "it goes to the place first");
    laptop.ask(&RemoveOldVault).unwrap();
    assert_ne!(
        cloud.raw()[&place(&laptop)],
        b"damaged".to_vec(),
        "whole again"
    );
}

#[test]
fn a_file_damaged_in_the_place_does_not_refuse_the_removal_for_ever() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    start(&laptop).unwrap();
    confirm(&laptop);
    cloud.store_raw(&place(&laptop), b"damaged");
    for d in [&phone, &tablet] {
        follow(d, &cloud, NEW);
    }
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    laptop.ask(&RemoveOldVault).unwrap();
}

#[test]
fn after_a_reconnect_a_damaged_place_file_does_not_refuse_the_removal() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    start(&laptop).unwrap();
    confirm(&laptop);
    for d in [&phone, &tablet] {
        follow(d, &cloud, NEW);
    }
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    laptop.ask(&DisconnectRemote).unwrap();
    cloud.store_raw(&place(&laptop), b"damaged");
    cloud.link(&laptop).unwrap();
    sync(&laptop, &cloud);
    sync(&laptop, &cloud);
    laptop.ask(&RemoveOldVault).unwrap();
}

/// Three devices that all use the re-keyed vault and hold [`TEXT`]; the first is done with it.
fn followed(cloud: &Cloud) -> [Device; 3] {
    let (laptop, phone, tablet) = three(cloud);
    save(&laptop, PAGE, TEXT);
    start(&laptop).unwrap();
    confirm(&laptop);
    for d in [&phone, &tablet] {
        follow(d, cloud, NEW);
    }
    sync(&laptop, cloud);
    sync(&laptop, cloud);
    [laptop, phone, tablet]
}

#[test]
fn a_file_damaged_in_the_place_long_after_is_replaced_before_the_old_copy_goes() {
    let cloud = Cloud::default();
    let [laptop, phone, _tablet] = followed(&cloud);
    cloud.store_raw(&place(&laptop), b"damaged");
    for d in [&laptop, &phone] {
        assert_eq!(sync(d, &cloud).failed_files, [page_file()]);
    }
    let first = laptop.ask(&RemoveOldVault).unwrap_err();
    let one = RemoveOldRefusal::NotCopied { count: 1 };
    assert_eq!(first, ApiError::RemoveOld(one));
    laptop.ask(&RemoveOldVault).unwrap();
    assert_ne!(cloud.raw()[&place(&laptop)], b"damaged".to_vec());
    assert_eq!(body(&laptop, PAGE), TEXT);
    assert_eq!(sync(&phone, &cloud).failed_files, [""; 0]);
    assert_eq!(body(&phone, PAGE), TEXT);
}

#[test]
fn a_confirmed_loss_does_not_refuse_the_removal_for_ever() {
    let cloud = Cloud::default();
    let [laptop, _phone, _tablet] = followed(&cloud);
    laptop.ask(&LockVault).unwrap();
    let old = laptop.manager.paths.older()[0].vault().join(page_file());
    for file in [laptop.vault_dir().join(page_file()), old] {
        fsx::write_atomic(&file, b"damaged").unwrap();
    }
    cloud.store_raw(&place(&laptop), b"damaged there");
    unlock(&laptop, NEW).unwrap();
    laptop.manager.lock().live = Some(Box::new(cloud));
    let acknowledge = ids(laptop.ask(&RemoveOldVault).unwrap_err());
    laptop.ask(&ConfirmRemoveOldVault { acknowledge }).unwrap();
}
