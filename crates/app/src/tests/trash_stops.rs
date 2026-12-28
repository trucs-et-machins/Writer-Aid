//! The app stopped part-way through deleting or restoring: every page is live, deleted, or
//! on the trash screen, and the writer can finish there.

use std::{fs, iter};

use wa_api::{LockVault, ParentNow};
use wa_domain::PageId;
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::join::unlock;
use super::lineage::{pair, settle};
use super::remote::Cloud;
use super::trash::{
    CHAPTER, Place, SCENES, assert_in_reach, binder, entry, listed, places, purge, restore, trash,
};
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// The chapter, then its scenes: the order in which their files are written.
fn tree() -> Vec<PageId> {
    let scenes = SCENES.iter().map(|page| demo_page_id(page));
    iter::once(demo_page_id(CHAPTER)).chain(scenes).collect()
}

/// `device` as an app that stopped once `act` had written `done` pages of the tree: the
/// files of the others are put back as they were. Started again and unlocked.
fn stopped(device: Device, done: usize, act: impl FnOnce(&Device)) -> Device {
    let file = |id: &PageId| device.vault_dir().join(format!("pages/{id}.wa"));
    let later = tree().split_off(done);
    let before: Vec<_> = later
        .iter()
        .map(|id| (file(id), fs::read(file(id)).unwrap()))
        .collect();
    act(&device);
    device.ask(&LockVault).unwrap();
    for (path, bytes) in before {
        fsx::write_atomic(&path, &bytes).unwrap();
    }
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    device
}

#[test]
fn deleting_everything_goes_on_after_a_restart_with_what_was_agreed() {
    let (mut device, _words) = Device::created();
    for page in ["s_tide", "s_lamp", CHAPTER, "part2"] {
        trash(&device, demo_page_id(page));
        device.manager.clock.advance(1_000);
    }
    let agreed: Vec<_> = listed(&device)
        .into_iter()
        .filter(|entry| entry.goes == wa_api::Goes::Itself)
        .collect();
    assert!(agreed.len() >= 3, "the chapter takes its older scene along");
    for entry in &agreed {
        let before = places(&device);
        purge(&device, entry).unwrap();
        let after = places(&device);
        let gone = after.iter().filter(|(id, at)| before[*id] != **at).count();
        assert_eq!(
            u32::try_from(gone),
            Ok(entry.purges),
            "exactly what it said"
        );
        device = device.restart(Fence::Dev);
        unlock(&device, PASSPHRASE).unwrap();
        assert_eq!(places(&device), after, "the restart changes nothing");
        assert_in_reach(&device, &tree());
    }
    assert!(listed(&device).is_empty(), "the trash is empty");
}

#[test]
fn a_restore_that_stopped_can_be_finished_from_the_trash() {
    for done in 1..=SCENES.len() {
        let (device, _words) = Device::created();
        let chapter = demo_page_id(CHAPTER);
        trash(&device, chapter);
        let device = stopped(device, done, |device| {
            restore(device, chapter);
        });
        assert_in_reach(&device, &tree());
        for id in tree().split_off(done) {
            assert_eq!(entry(&device, id).parent, ParentNow::Here);
            restore(&device, id);
        }
        let live = places(&device);
        assert!(tree().iter().all(|id| live[id] == Place::Live));
        assert_in_reach(&device, &tree());
    }
}

#[test]
fn a_deletion_that_stopped_leaves_the_rest_in_the_trash_on_both_devices() {
    for done in 1..=SCENES.len() {
        let cloud = Cloud::default();
        let (laptop, phone) = pair(&cloud);
        let chapter = demo_page_id(CHAPTER);
        trash(&laptop, chapter);
        settle(&[&laptop, &phone]);
        let laptop = stopped(laptop, done, |device| {
            purge(device, &entry(device, chapter)).unwrap();
        });
        cloud.link(&laptop).unwrap();
        settle(&[&laptop, &phone]);
        for device in [&laptop, &phone] {
            assert_in_reach(device, &tree());
            for id in tree().split_off(done) {
                assert_eq!(entry(device, id).parent, ParentNow::Gone);
            }
        }
        let rest = tree().split_off(done);
        restore(&phone, rest[0]);
        assert!(
            binder(&phone).iter().any(|page| page.0 == rest[0]),
            "restored on its own"
        );
        for id in &rest[1..] {
            purge(&phone, &entry(&phone, *id)).unwrap();
        }
        settle(&[&laptop, &phone]);
        assert_eq!(places(&laptop), places(&phone));
        assert_eq!(places(&laptop)[&rest[0]], Place::Live);
    }
}
