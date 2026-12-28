//! One device deletes for good while the other, not having heard, restores or edits: the
//! text stays in the binder of both. A restore, and its undo, arrive as they were made.

use std::iter;

use wa_api::{GetPage, ListSnapshots, SyncNow, UndoRestore};
use wa_domain::PageId;
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::Device;
use super::join::save;
use super::lineage::{pair, settle};
use super::remote::Cloud;
use super::trash::{
    CHAPTER, Place, SCENES, binder, entry, listed, places, purge, records, restore, snapshot, trash,
};

const SCENE: &str = "s_lamp";

/// The text the tests give a page.
fn text(page: &str) -> String {
    format!("Synthetic text of {page}.")
}

/// The pages that go with `root`: a scene alone, or the chapter with its scenes.
fn with(root: &str) -> Vec<&str> {
    let scenes = SCENES.iter().copied().filter(|_| root == CHAPTER);
    iter::once(root).chain(scenes).collect()
}

/// The laptop deletes `root` for good while the phone, which has not heard, does `act`;
/// both sync until settled, the phone first or last.
fn at_once(root: &str, phone_first: bool, act: impl Fn(&Device)) -> [Device; 2] {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    for page in with(root) {
        save(&laptop, page, &text(page));
    }
    snapshot(&laptop, demo_page_id(SCENE));
    trash(&laptop, demo_page_id(root));
    settle(&[&laptop, &phone]);
    act(&phone);
    purge(&laptop, &entry(&laptop, demo_page_id(root))).unwrap();
    if phone_first {
        phone.ask(&SyncNow).unwrap();
    }
    settle(&[&laptop, &phone]);
    [laptop, phone]
}

/// The binder pages of `device` whose text is `text`.
fn holding(device: &Device, text: &str) -> Vec<(PageId, String)> {
    let found = binder(device).into_iter().filter(|page| page.2 == text);
    found.map(|(id, title, _)| (id, title)).collect()
}

/// Checks that `text`, of the deleted `page`, is in the binder once, as a conflict copy.
fn assert_copied(device: &Device, page: &str, text: &str) {
    assert_eq!(places(device)[&demo_page_id(page)], Place::Gone, "{page}");
    let copies = holding(device, text);
    assert_eq!(copies.len(), 1, "{page}: one copy, no more");
    let (id, title) = &copies[0];
    assert!(title.ends_with("(conflict copy)"), "{page}: says so");
    let tags = device.ask(&GetPage { id: *id }).unwrap().page.meta.tags;
    assert!(
        tags.iter().any(|tag| tag == "conflict"),
        "{page}: to review"
    );
}

#[test]
fn a_restore_during_a_deletion_leaves_every_text_in_the_binder() {
    for (root, phone_first) in [
        (SCENE, true),
        (SCENE, false),
        (CHAPTER, true),
        (CHAPTER, false),
    ] {
        let devices = at_once(root, phone_first, |phone| {
            let restored = restore(phone, demo_page_id(root));
            assert_eq!(restored.pages.len(), with(root).len());
        });
        for device in &devices {
            for page in with(root) {
                assert_copied(device, page, &text(page));
            }
        }
    }
}

#[test]
fn a_page_restored_during_its_deletion_loses_its_snapshots() {
    for phone_first in [true, false] {
        let scene = demo_page_id(SCENE);
        let devices = at_once(SCENE, phone_first, |phone| {
            restore(phone, scene);
        });
        for device in &devices {
            let kept = records(device, ObjectKind::Snapshot);
            let of_scene: Vec<_> = kept
                .iter()
                .filter(|(_, record)| record["page"] == scene.to_string())
                .collect();
            assert_eq!(of_scene.len(), 1);
            assert_eq!(
                of_scene[0].1["state"], "gone",
                "the deletion wins for the snapshots: only the current text survives"
            );
            let (copy, _title) = holding(device, &text(SCENE)).remove(0);
            let listed = device.ask(&ListSnapshots { id: copy }).unwrap();
            assert!(listed.is_empty(), "the conflict copy starts with none");
        }
    }
}

#[test]
fn an_edit_during_a_deletion_leaves_the_edited_text_in_the_binder() {
    let edited = "Edited while it was deleted elsewhere.";
    for root in [SCENE, CHAPTER] {
        for phone_first in [true, false] {
            let devices = at_once(root, phone_first, |phone| save(phone, SCENE, edited));
            for device in &devices {
                assert_copied(device, SCENE, edited);
                for page in with(root) {
                    assert_eq!(places(device)[&demo_page_id(page)], Place::Gone);
                    let old = holding(device, &text(page));
                    assert!(old.is_empty(), "{page}: only the edit comes back");
                }
            }
        }
    }
}

#[test]
fn a_chapter_restored_from_the_middle_outlives_its_book_on_both_devices() {
    for phone_restores in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        let (book, chapter) = (demo_page_id("book"), demo_page_id(CHAPTER));
        trash(&laptop, book);
        settle(&[&laptop, &phone]);
        restore(if phone_restores { &phone } else { &laptop }, chapter);
        settle(&[&phone, &laptop]);
        purge(&laptop, &entry(&laptop, book)).unwrap();
        settle(&[&laptop, &phone]);
        for device in [&laptop, &phone] {
            let now = places(device);
            for page in ["book", "part1", "ch2", "s_rules", "part2", "iris"] {
                assert_eq!(now[&demo_page_id(page)], Place::Gone, "{page}");
            }
            let shown: Vec<PageId> = binder(device).into_iter().map(|page| page.0).collect();
            for page in with(CHAPTER) {
                assert_eq!(now[&demo_page_id(page)], Place::Live, "{page}");
                assert!(shown.contains(&demo_page_id(page)), "{page}: in the binder");
            }
            let copies = binder(device)
                .into_iter()
                .filter(|page| page.1.ends_with("(conflict copy)"));
            assert_eq!(copies.count(), 0, "nothing was in conflict");
        }
    }
}

#[test]
fn a_restore_taken_back_is_the_same_single_group_on_the_other_device() {
    for heard_between in [true, false] {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        let chapter = demo_page_id(CHAPTER);
        trash(&laptop, chapter);
        settle(&[&laptop, &phone]);
        let before = entry(&phone, chapter);
        let count = listed(&phone).len();
        laptop.manager.clock.advance(5_000);
        let restored = restore(&laptop, chapter);
        if heard_between {
            settle(&[&laptop, &phone]);
            assert_eq!(places(&phone)[&chapter], Place::Live, "restored there too");
        }
        laptop.ask(&UndoRestore { restored }).unwrap();
        settle(&[&laptop, &phone]);
        assert_eq!(listed(&phone), listed(&laptop), "the same trash");
        assert_eq!(listed(&phone).len(), count, "one group, not one per page");
        let after = entry(&phone, chapter);
        assert_eq!(after.trashed, before.trashed, "with the time it had");
        assert_eq!((after.with, after.purges), (3, 4));
    }
}
