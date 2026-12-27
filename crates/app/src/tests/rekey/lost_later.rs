//! What a generation that lost a rival re-key writes after its versions were set aside for the
//! winner (WB-70, ADR 0026): later edits and pictures that failed are set aside too, and the
//! winner is not followed before that.

use std::fs;
use std::path::PathBuf;

use serde_json::json;
use wa_api::ApiError;
use wa_domain::Id;
use wa_vault::{ObjectKind, fsx, read_stored, write_new_object};

use super::super::Device;
use super::super::join::{save, unlock};
use super::super::lineage::{PAGE, count};
use super::super::pin_conflicts::{call, move_pin, shown, spots};
use super::super::remote::Cloud;
use super::sealed_lost::{MINE, lost};
use super::second::NEWER;
use super::{relock, sync};
use crate::fence::Fence;
use crate::paths::lost_note;
use crate::session::follow::losing_base;

const LATER: &str = "Written after the versions were set aside.";
/// The raw id of the picture of these tests.
const IMAGE: [u8; 16] = [0x44; 16];
const BYTES: &[u8] = b"synthetic picture bytes";

/// A picture written into the open vault of `device`.
fn picture_on(device: &Device) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::from_bytes(IMAGE);
    let meta = br#"{"state":"live","name":"Map"}"#;
    write_new_object(vault, ObjectKind::Blob, &id, BYTES).unwrap();
    write_new_object(vault, ObjectKind::Attachment, &id, meta).unwrap();
}

/// Whether the open vault of `device` holds the picture's bytes.
fn holds_picture(device: &Device) -> bool {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let found = read_stored(vault, ObjectKind::Blob, &Id::<()>::from_bytes(IMAGE));
    found.unwrap().is_some_and(|it| it.as_slice() == BYTES)
}

/// Where the picture's bytes are set aside for the winner.
fn aside(device: &Device) -> PathBuf {
    let base = losing_base(&device.manager.paths).unwrap().unwrap();
    let id = Id::<()>::from_bytes(IMAGE);
    base.kept().join(format!("blobs-{id}-lost.wa"))
}

/// `device` cannot follow the winner before its own passphrase was used once more.
fn refused(device: &Device) {
    let why = unlock(device, NEWER).unwrap_err();
    let ApiError::Invalid(why) = why else {
        panic!("{why:?}");
    };
    assert!(why.contains("the passphrase this device used"), "{why}");
}

/// Both devices sync until nothing is left to send.
fn settle(cloud: &Cloud, laptop: &Device, phone: &Device) {
    for _round in 0..3 {
        sync(laptop, cloud);
        sync(phone, cloud);
    }
}

#[test]
fn edits_made_after_the_loss_was_noticed_reach_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    assert!(lost_note(&laptop.manager.paths).is_file(), "set aside once");
    save(&laptop, PAGE, LATER);
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    for device in [&laptop, &phone] {
        assert_eq!(count(device, LATER), 1, "kept, once");
    }
}

#[test]
fn edits_made_at_a_later_unlock_of_the_loser_reach_the_winner() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    for text in ["An edit in between.", LATER] {
        relock(&laptop, MINE).unwrap();
        save(&laptop, PAGE, text);
    }
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    assert_eq!(count(&phone, LATER), 1, "the last version");
    assert_eq!(count(&phone, "An edit in between."), 0, "no older copy");
}

#[test]
fn an_edit_cut_off_by_a_crash_holds_the_loser_back_until_it_is_set_aside() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    save(&laptop, PAGE, LATER);
    let laptop = laptop.restart(Fence::Dev);
    refused(&laptop);
    unlock(&laptop, MINE).unwrap();
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    assert_eq!(count(&phone, LATER), 1);
}

#[test]
fn a_picture_that_could_not_be_set_aside_is_tried_again() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    picture_on(&laptop);
    save(&laptop, PAGE, LATER);
    let blocked = aside(&laptop);
    fs::create_dir_all(&blocked).unwrap();
    sync(&laptop, &cloud);
    laptop.ask(&wa_api::LockVault).unwrap();
    refused(&laptop);
    fs::remove_dir(&blocked).unwrap();
    unlock(&laptop, MINE).unwrap();
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    assert!(holds_picture(&laptop));
    assert!(holds_picture(&phone));
    assert_eq!(count(&phone, LATER), 1, "the page came too");
}

#[test]
fn a_damaged_picture_never_holds_the_loser_back() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    save(&laptop, PAGE, LATER);
    let blob = format!("blobs/{}.wa", Id::<()>::from_bytes(IMAGE));
    let blob = laptop.vault_dir().join(blob);
    fsx::write_atomic(&blob, b"damaged").unwrap();
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    assert_eq!(count(&phone, LATER), 1);
    assert_eq!(fs::read(&blob).unwrap(), b"damaged", "it stays as it was");
}

#[test]
fn a_note_of_an_older_version_is_not_trusted() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    save(&laptop, PAGE, LATER);
    let base = losing_base(&laptop.manager.paths).unwrap().unwrap();
    let id = wa_vault::Vault::read_header(&base.vault()).unwrap();
    let old = serde_json::to_vec(&id.vault_id()).unwrap();
    let laptop = laptop.restart(Fence::Dev);
    fsx::write_atomic(&lost_note(&laptop.manager.paths), &old).unwrap();
    refused(&laptop);
    unlock(&laptop, MINE).unwrap();
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    assert_eq!(count(&phone, LATER), 1);
}

#[test]
fn a_pin_moved_again_and_again_by_the_loser_stays_one_pin() {
    let cloud = Cloud::default();
    let (laptop, phone) = lost(&cloud);
    let page = |kind: &str| {
        let args = json!({"kind": kind, "title": kind, "parent": null, "after": null});
        call(&laptop, "page.create", args).unwrap()
    };
    let (map, spot) = (page("map"), page("character"));
    let draft = json!({"map": map, "page": spot, "x": 1, "y": 1, "label": ""});
    let args = json!({"id": null, "base": null, "draft": draft});
    let pin = call(&laptop, "pin.save", args).unwrap();
    for x in [10, 20, 30] {
        relock(&laptop, MINE).unwrap();
        move_pin(&laptop, &map, pin.as_str().unwrap(), x, 1);
    }
    relock(&laptop, NEWER).unwrap();
    settle(&cloud, &laptop, &phone);
    for device in [&laptop, &phone] {
        assert_eq!(spots(&shown(device, &map)), [(30, 1)]);
    }
}
