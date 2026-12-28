//! The dialog that asks to delete for good, open on one device while the other changes what
//! it is about: the deletion is refused, and nothing is lost on either device.

use std::collections::BTreeMap;

use wa_api::{AddMark, ApiError, EditMark, ListMarks, ListSnapshots, ReadTrash, SyncNow};
use wa_domain::{MarkKind, PageId};
use wa_workspace::demo_page_id;

use super::Device;
use super::join::{body, save};
use super::lineage::{pair, settle};
use super::remote::Cloud;
use super::trash::{
    CHAPTER, Place, SCENES, entry, listed, places, purge, restore, snapshot, trash,
};

const SCENE: &str = "s_lamp";

/// Lets the phone `act` while the laptop's dialog about `page` is open, and hear of it
/// before the writer agrees: refused, with everything as the phone left it on both.
fn refused(page: &str, act: impl Fn(&Device)) -> [Device; 2] {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    trash(&laptop, demo_page_id(page));
    settle(&[&laptop, &phone]);
    let agreed = entry(&laptop, demo_page_id(page));
    act(&phone);
    let left = (places(&phone), texts(&phone));
    phone.ask(&SyncNow).unwrap();
    laptop.ask(&SyncNow).unwrap();
    assert_eq!(purge(&laptop, &agreed), Err(ApiError::Conflict));
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let now = (places(device), texts(device));
        assert!(now == left, "all as the phone left it, without copies");
    }
    [laptop, phone]
}

/// The texts of the chapter and its scenes, trashed or not.
fn texts(device: &Device) -> Vec<String> {
    let pages = SCENES.iter().chain(&[CHAPTER]);
    pages.map(|page| body(device, page)).collect()
}

fn place(places: &BTreeMap<PageId, Place>, page: &str) -> Place {
    places[&demo_page_id(page)]
}

#[test]
fn a_page_restored_elsewhere_is_not_deleted() {
    for page in [SCENE, CHAPTER] {
        for device in refused(page, |phone| {
            restore(phone, demo_page_id(page));
        }) {
            assert_eq!(place(&places(&device), page), Place::Live);
        }
    }
}

#[test]
fn a_page_edited_elsewhere_is_not_deleted() {
    for page in [SCENE, CHAPTER] {
        for device in refused(page, |phone| save(phone, SCENE, "Edited on the phone.")) {
            assert_eq!(place(&places(&device), SCENE), Place::Live, "it came back");
            assert_eq!(body(&device, SCENE), "Edited on the phone.");
        }
    }
}

#[test]
fn one_more_snapshot_taken_elsewhere_is_not_deleted_unseen() {
    for page in [SCENE, CHAPTER] {
        for device in refused(page, |phone| snapshot(phone, demo_page_id(SCENE))) {
            let id = demo_page_id(SCENE);
            assert_eq!(device.ask(&ListSnapshots { id }).unwrap().len(), 1);
            let shown = entry(&device, demo_page_id(page));
            assert_eq!(shown.snapshots, 1, "the next dialog says so");
        }
    }
}

#[test]
fn agreeing_again_deletes_only_what_is_still_in_the_trash() {
    let [laptop, phone] = refused(CHAPTER, |phone| {
        restore(phone, demo_page_id(SCENE));
    });
    let again = entry(&laptop, demo_page_id(CHAPTER));
    assert_eq!(again.purges, 3, "the chapter and two scenes");
    purge(&laptop, &again).unwrap();
    settle(&[&laptop, &phone]);
    for device in [&laptop, &phone] {
        let now = places(device);
        assert_eq!(place(&now, SCENE), Place::Live);
        for page in [CHAPTER, "s_arrival", "s_supper"] {
            assert_eq!(place(&now, page), Place::Gone, "{page}");
        }
        assert!(listed(device).iter().all(|entry| entry.id != again.id));
    }
}

#[test]
fn a_note_added_elsewhere_stops_the_deletion_and_is_shown() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let page = demo_page_id(SCENE);
    trash(&laptop, page);
    let agreed = entry(&laptop, page);
    let text = body(&phone, SCENE);
    let to = u32::try_from(text.char_indices().nth(12).unwrap().0).unwrap();
    let kind = MarkKind::Fix;
    let from = 0;
    phone
        .ask(&AddMark {
            page,
            from,
            to,
            kind,
            note: String::new(),
            pays_off: None,
        })
        .unwrap();
    let marks = phone.ask(&ListMarks).unwrap();
    let id = marks
        .iter()
        .find(|mark| mark.page == page && mark.at == Some(0))
        .unwrap()
        .id;
    let note = "Synthetic note about the ending.".to_owned();
    phone
        .ask(&EditMark {
            id,
            kind,
            note: note.clone(),
            pays_off: None,
        })
        .unwrap();
    settle(&[&phone, &laptop]);
    assert_eq!(purge(&laptop, &agreed), Err(ApiError::Conflict));
    let read = laptop
        .ask(&ReadTrash {
            id: page,
            snapshot: None,
        })
        .unwrap();
    assert!(read.notes.iter().any(|(_, held)| *held == note), "shown");
}
