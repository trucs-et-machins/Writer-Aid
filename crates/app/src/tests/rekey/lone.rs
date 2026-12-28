//! A re-key on a device that does not sync, or stopped syncing: the old folder can go, and
//! nothing this device wrote goes with it (ADR 0031).

use wa_api::{
    DisconnectRemote, GetBridge, GetPage, PurgePage, RemoveOldVault, SetBridge, SetLastOpen,
    TrashPage,
};
use wa_domain::Id;
use wa_vault::{ObjectKind, read_stored, stored_ids};
use wa_workspace::demo_page_id;

use super::super::Device;
use super::super::image_purge::{map, purge, readable, set, store};
use super::super::join::{body, save, unlock};
use super::super::lineage::{PAGE, count};
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::left_out::{TEXT, alone};
use super::second::{NEWER, follow, start_again};
use super::{NEW, relock, sync};
use crate::tests::contains;

const LATER: &str = "A whole new chapter written after the passphrase change.";
const NOTE: &str = "Next: the harbour burns.";

/// How many page files of `device` hold [`NOTE`]: a note page is no page of the binder.
fn note_pages(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = stored_ids(vault, ObjectKind::Page).unwrap().into_iter();
    let plain = ids
        .filter_map(|id| read_stored(vault, ObjectKind::Page, &Id::<()>::from_bytes(id)).unwrap());
    plain
        .filter(|plain| contains(plain, NOTE.as_bytes()))
        .count()
}

/// Whether `device` still shows [`NOTE`], as its note or as a page.
fn keeps_note(device: &Device) -> bool {
    let note = device.ask(&GetBridge).unwrap().0;
    note.is_some_and(|note| note.text == NOTE) || note_pages(device) == 1
}

#[test]
fn the_bridge_note_survives_the_removal_of_the_old_folder() {
    let cloud = Cloud::default();
    let (laptop, phone, _tablet) = three(&cloud);
    cloud.cut_after(0);
    phone
        .ask(&SetBridge {
            text: NOTE.to_owned(),
            page: None,
        })
        .unwrap();
    cloud.heal();
    start(&laptop).unwrap();
    confirm(&laptop);
    sync(&phone, &cloud);
    phone.ask(&DisconnectRemote).unwrap();
    relock(&phone, NEW).unwrap();
    let page = demo_page_id("maren");
    phone.ask(&SetLastOpen { page, cursor: 0 }).unwrap();
    assert!(!phone.ask(&RemoveOldVault).unwrap().old_folder);
    assert!(keeps_note(&phone), "the note never sent is still here");
}

#[test]
fn the_bridge_note_never_sent_follows_a_rekey() {
    let cloud = Cloud::default();
    let (laptop, phone, _tablet) = three(&cloud);
    cloud.cut_after(0);
    phone
        .ask(&SetBridge {
            text: NOTE.to_owned(),
            page: None,
        })
        .unwrap();
    cloud.heal();
    start(&laptop).unwrap();
    confirm(&laptop);
    follow(&phone, &cloud, NEW);
    assert!(keeps_note(&phone));
}

#[test]
fn a_disconnected_device_follows_and_loses_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, PAGE, TEXT);
    for d in [&laptop, &phone, &tablet] {
        sync(d, &cloud);
    }
    cloud.cut_after(0);
    save(&phone, "maren", "Phone only.");
    cloud.heal();
    start(&laptop).unwrap();
    confirm(&laptop);
    let id = demo_page_id(PAGE);
    laptop.ask(&TrashPage { id }).unwrap();
    laptop.ask(&PurgePage { id, seen: None }).unwrap();
    sync(&laptop, &cloud);
    sync(&phone, &cloud);
    phone.ask(&DisconnectRemote).unwrap();
    relock(&phone, NEW).unwrap();
    assert_eq!(body(&phone, "maren"), "Phone only.");
    assert_eq!(body(&phone, PAGE), TEXT);
    let page = demo_page_id("maren");
    phone.ask(&SetLastOpen { page, cursor: 0 }).unwrap();
    cloud.link(&phone).unwrap();
    for d in [&phone, &laptop, &phone, &laptop] {
        sync(d, &cloud);
    }
    assert!(phone.ask(&GetPage { id }).is_err(), "purge wins");
    assert!(laptop.ask(&GetPage { id }).is_err(), "purge wins on laptop");
    let text = body(&laptop, "maren");
    assert!(text == "Phone only." || count(&laptop, "Phone only.") > 0);
}

#[test]
fn three_generations_and_a_restart_without_sync() {
    let device = alone();
    store(&device, 47);
    let dock = map(&device, "Dock");
    set(&device, dock, 47);
    start(&device).unwrap();
    confirm(&device);
    save(&device, PAGE, LATER);
    start_again(&device).unwrap();
    confirm(&device);
    let device = device.restart(crate::fence::Fence::Dev);
    unlock(&device, NEWER).unwrap();
    assert_eq!(body(&device, PAGE), LATER);
    assert_eq!(count(&device, TEXT) + count(&device, LATER), 1);
    assert!(readable(&device, 47));
    purge(&device, dock).unwrap();
    assert!(!device.ask(&RemoveOldVault).unwrap().old_folder);
    assert!(!readable(&device, 47));
}

#[test]
fn the_old_folder_can_go_on_a_device_that_does_not_sync() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = three(&cloud);
    laptop.ask(&DisconnectRemote).unwrap();
    start(&laptop).unwrap();
    confirm(&laptop);
    laptop.ask(&RemoveOldVault).unwrap();
}
