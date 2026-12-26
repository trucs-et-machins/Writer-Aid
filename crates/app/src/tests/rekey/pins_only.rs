//! A vault with pins and no pictures (ADR 0029): Remove-old brings a pin only the older folder
//! holds into the new generation and shows it at once, and names a lost pin as a pin.

use std::fs;

use wa_api::{ApiError, LockVault, LostKind, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::{confirm, lock_others, start, three};
use super::images::without_sync_place;
use super::pins::{LIVE, follow, held_in_new, pin_on, record};
use super::{NEW, sync};

/// Three devices on one place, re-keyed by the laptop, which held the pin; the others follow.
fn rekeyed_with_a_pin(cloud: &Cloud) -> Device {
    let (laptop, phone, tablet) = three(cloud);
    pin_on(&laptop, LIVE, &record(LIVE, "live"));
    sync(&laptop, cloud);
    lock_others(&laptop, &[&phone, &tablet]);
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, cloud);
    follow(&tablet, cloud);
    sync(&laptop, cloud);
    sync(&laptop, cloud);
    laptop
}

/// Whether the open workspace of `device` holds the pin.
fn in_workspace(device: &Device) -> bool {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    open.workspace.pins().get(Id::from_bytes(LIVE)).is_some()
}

#[test]
fn remove_old_brings_the_only_copy_of_a_pin_across_and_shows_it() {
    let cloud = Cloud::default();
    let laptop = rekeyed_with_a_pin(&cloud);
    let older = laptop.manager.paths.older();
    assert!(
        !older[0].vault().join("attachments").exists(),
        "no pictures"
    );
    assert!(!older[0].vault().join("blobs").exists(), "no pictures");
    laptop.ask(&LockVault).unwrap();
    fs::remove_dir_all(laptop.manager.paths.vault().join("pins")).unwrap();
    unlock(&laptop, NEW).unwrap();
    assert!(!in_workspace(&laptop), "only the older folder holds it");
    without_sync_place(&laptop);
    laptop.ask(&RemoveOldVault).unwrap();
    assert!(in_workspace(&laptop), "shown without another unlock");
    assert_eq!(held_in_new(&laptop, LIVE), Some(record(LIVE, "live")));
}

#[test]
fn a_lost_pin_is_listed_as_a_pin() {
    let cloud = Cloud::default();
    let laptop = rekeyed_with_a_pin(&cloud);
    without_sync_place(&laptop);
    let stray = Id::<()>::from_bytes([5; 16]).to_string();
    let kept = laptop.manager.paths.older()[0].kept();
    fs::create_dir_all(&kept).unwrap();
    let file = kept.join(format!("pins-{stray}-1.wa"));
    wa_vault::fsx::write_atomic(&file, b"not an envelope").unwrap();
    let ApiError::RemoveOld(RemoveOldRefusal::LostImages { images }) =
        laptop.ask(&RemoveOldVault).unwrap_err()
    else {
        panic!("an unreadable set-aside pin is lost, to be confirmed");
    };
    let listed: Vec<_> = images.iter().map(|i| (i.id.as_str(), i.kind)).collect();
    assert_eq!(listed, [(stray.as_str(), LostKind::Pin)]);
}
