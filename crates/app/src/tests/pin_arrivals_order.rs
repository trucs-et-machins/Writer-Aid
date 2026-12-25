//! A removal set aside while no pin file is here, in either file order, and a damaged pin
//! file that a set-aside removal must not replace (PR 13a review). A live version is removed
//! only when the removal saw it; one it did not see stays set aside.

use std::fs;
use std::path::PathBuf;

use wa_api::{LockVault, PinDraft, PinRemove, UnreadableVersions};
use wa_domain::{Id, PinId};
use wa_sync::lineage::{Dot, Lineage};
use wa_vault::{ObjectKind, fsx};

use super::join::unlock;
use super::pin_arrivals::{conflict_copies, flagged};
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;

/// Whether the removal was made by a device that had the live version.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Yes,
    No,
}

/// Which of the two set-aside files is read first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    RemovalFirst,
    LiveFirst,
}

const ID: &str = "0123456789abcdefghjkmnpqrs";

fn live() -> String {
    format!(
        r#"{{"state":"live","id":"{ID}","map":"00000000000000000000000001",
        "page":"00000000000000000000000002","x":7,"y":8,"label":"the version","created":1,"updated":2}}"#
    )
}

/// [`live`] as the writer sees it.
fn seen_draft() -> PinDraft {
    PinDraft {
        map: Id::from_bytes(
            *Id::<()>::parse("00000000000000000000000001")
                .unwrap()
                .as_bytes(),
        ),
        page: Id::from_bytes(
            *Id::<()>::parse("00000000000000000000000002")
                .unwrap()
                .as_bytes(),
        ),
        x: 7,
        y: 8,
        label: "the version".to_owned(),
    }
}

fn marker() -> String {
    format!(r#"{{"state":"gone","id":"{ID}","deleted":5}}"#)
}

fn raw_id() -> [u8; 16] {
    *Id::<()>::parse(ID).unwrap().as_bytes()
}

fn pin_file(device: &Device) -> PathBuf {
    device.vault_dir().join(format!("pins/{ID}.wa"))
}

fn write(device: &Device, plain: &str) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(ID).unwrap();
    vault.write(ObjectKind::Pin, &id, plain.as_bytes()).unwrap();
}

/// Whether the open workspace holds the pin.
fn held(device: &Device) -> bool {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    open.workspace
        .pins()
        .get(PinId::from_bytes(raw_id()))
        .is_some()
}

/// Stores the live version with a stamp of its own, as a pin a device saved carries.
fn store_live(device: &Device) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let mut value: serde_json::Value = serde_json::from_str(&live()).unwrap();
    let own = Dot::fresh().unwrap();
    Lineage::stamp_with(&mut value, None, own, &serde_json::Map::new()).unwrap();
    let id = Id::<()>::parse(ID).unwrap();
    vault
        .write(ObjectKind::Pin, &id, &serde_json::to_vec(&value).unwrap())
        .unwrap();
}

/// A live version and a removal of it, the removal made by a device that saw the version when
/// `seen`, or by one that never had it. Both are set aside with no pin file here; the file
/// names put the removal first or second. Answers the device, the live version's bytes and
/// the set-aside live file.
fn set_aside(seen: Seen, order: Order) -> (Device, Vec<u8>, PathBuf) {
    let (seen, removal_first) = (seen == Seen::Yes, order == Order::RemovalFirst);
    let (device, _words) = Device::created();
    store_live(&device);
    let live_bytes = fs::read(pin_file(&device)).unwrap();
    let device = if seen {
        device.ask(&LockVault).unwrap();
        let device = device.restart(Fence::Dev);
        unlock(&device, PASSPHRASE).unwrap();
        device
            .ask(&PinRemove {
                id: PinId::from_bytes(raw_id()),
                base: seen_draft(),
            })
            .unwrap();
        device
    } else {
        fs::remove_file(pin_file(&device)).unwrap();
        device.ask(&LockVault).unwrap();
        let device = device.restart(Fence::Dev);
        unlock(&device, PASSPHRASE).unwrap();
        write(&device, &marker());
        device
    };
    let marker_bytes = fs::read(pin_file(&device)).unwrap();
    fs::remove_file(pin_file(&device)).unwrap();
    device.ask(&LockVault).unwrap();
    let (removal, live_name) = if removal_first {
        (format!("pins-{ID}-1.wa"), format!("pins-{ID}-2.wa"))
    } else {
        (format!("pins-{ID}-2.wa"), format!("pins-{ID}-1.wa"))
    };
    let kept = device.manager.paths.kept();
    fsx::write_atomic(&kept.join(removal), &marker_bytes).unwrap();
    let live_file = kept.join(live_name);
    fsx::write_atomic(&live_file, &live_bytes).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    (device, live_bytes, live_file)
}

#[test]
fn a_removal_set_aside_with_no_pin_file_removes_the_version_it_saw_when_it_comes_first() {
    let (device, _bytes, _file) = set_aside(Seen::Yes, Order::RemovalFirst);
    assert!(!held(&device), "the removal wins");
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "nothing set aside: {:?}",
        files_under(&device.manager.paths.kept())
            .iter()
            .map(|f| f.0.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_removal_set_aside_with_no_pin_file_removes_the_version_it_saw_when_it_comes_second() {
    let (device, _bytes, _file) = set_aside(Seen::Yes, Order::LiveFirst);
    assert!(!held(&device), "the removal wins");
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "nothing set aside: {:?}",
        files_under(&device.manager.paths.kept())
            .iter()
            .map(|f| f.0.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_removal_set_aside_with_no_pin_file_keeps_a_version_it_did_not_see_when_it_comes_first() {
    let (device, _bytes, _file) = set_aside(Seen::No, Order::RemovalFirst);
    assert!(!held(&device), "the removal is held");
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "the live version is no longer set aside"
    );
    assert_eq!(flagged(&device), 1, "the live version is a conflict copy");
    let copy = &conflict_copies(&device)[0];
    assert_eq!(copy["label"], "the version", "the copy holds its label");
    assert_eq!(copy["x"], 7, "and its place");
    assert_eq!(copy["y"], 8, "and its place");
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_removal_set_aside_with_no_pin_file_keeps_a_version_it_did_not_see_when_it_comes_second() {
    let (device, _bytes, _file) = set_aside(Seen::No, Order::LiveFirst);
    assert!(!held(&device), "the removal wins over what it did not see");
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "the live version is no longer set aside"
    );
    assert_eq!(flagged(&device), 1, "the live version is kept as a copy");
    let copy = &conflict_copies(&device)[0];
    assert_eq!(copy["label"], "the version", "the copy holds its label");
    assert_eq!(copy["x"], 7, "and its place");
    assert_eq!(copy["y"], 8, "and its place");
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_damaged_pin_file_is_not_overwritten_by_a_removal_set_aside() {
    let (device, _words) = Device::created();
    write(&device, &marker());
    let marker_bytes = fs::read(pin_file(&device)).unwrap();
    let damaged = b"not a pin file".to_vec();
    fsx::write_atomic(&pin_file(&device), &damaged).unwrap();
    let kept = device.manager.paths.kept().join(format!("pins-{ID}-1.wa"));
    fsx::write_atomic(&kept, &marker_bytes).unwrap();
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        fs::read(pin_file(&device)).unwrap(),
        damaged,
        "left as it was"
    );
    assert_eq!(
        fs::read(&kept).unwrap(),
        marker_bytes,
        "the removal stays set aside"
    );
    assert!(device.ask(&UnreadableVersions).unwrap() >= 1, "and counted");
}
