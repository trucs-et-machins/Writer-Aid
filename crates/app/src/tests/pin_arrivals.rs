//! Pins that reach this device by sync are held at once, and a pin set aside before the
//! update is imported (ADR 0029, PR 13a). Losing versions stay set aside, as before.

use std::fs;
use std::path::PathBuf;

use wa_api::{LockVault, UnreadableVersions};
use wa_domain::{Id, PinId};
use wa_vault::{ObjectKind, fsx};

use super::join::unlock;
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;
use crate::load::Object;

const ID: &str = "0123456789abcdefghjkmnpqrs";

fn live(label: &str) -> String {
    placed(label, 1, 2)
}

fn placed(label: &str, x: u32, y: u32) -> String {
    format!(
        r#"{{"state":"live","id":"{ID}","map":"00000000000000000000000001",
        "page":"00000000000000000000000002","x":{x},"y":{y},"label":"{label}","created":1,"updated":2}}"#
    )
}

/// The conflict copies held in the vault of `device`, as their records.
pub(super) fn conflict_copies(device: &Device) -> Vec<serde_json::Value> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(ObjectKind::Pin).unwrap();
    let records = ids.into_iter().filter_map(|raw| {
        let plain = vault
            .read(ObjectKind::Pin, &Id::<()>::from_bytes(raw))
            .ok()??;
        serde_json::from_slice::<serde_json::Value>(&plain).ok()
    });
    records
        .filter(|record| record["conflict"] == true)
        .collect()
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

/// How many pins the open workspace holds flagged as conflict copies.
pub(super) fn flagged(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    inner
        .session
        .unlocked_mut()
        .unwrap()
        .workspace
        .pins()
        .flagged()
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

/// Reads the pin file back, as sync would after a download.
fn fold(device: &Device) -> bool {
    let mut inner = device.manager.lock();
    let object = Object {
        kind: ObjectKind::Pin,
        id: raw_id(),
    };
    inner.session.unlocked_mut().unwrap().fold(object)
}

#[test]
fn a_pin_that_arrives_by_sync_is_held_without_an_unlock() {
    let (device, _words) = Device::created();
    write(&device, &live("arrived"));
    assert!(!held(&device), "nothing held before the download");
    assert!(fold(&device));
    assert!(held(&device), "held at once");
}

#[test]
fn a_removal_that_arrives_by_sync_drops_the_pin_without_an_unlock() {
    let (device, _words) = Device::created();
    write(&device, &live("arrived"));
    assert!(fold(&device));
    assert!(held(&device), "held before the removal arrives");
    write(&device, &marker());
    assert!(fold(&device));
    assert!(!held(&device), "dropped at once");
}

#[test]
fn a_pin_that_arrives_unreadable_is_forgotten_without_an_unlock() {
    let (device, _words) = Device::created();
    write(&device, &live("arrived"));
    assert!(fold(&device));
    write(
        &device,
        &format!(r#"{{"state":"later","id":"{ID}","map":"00000000000000000000000001"}}"#),
    );
    assert!(!fold(&device), "a newer state is unreadable");
    assert!(!held(&device), "the held copy is forgotten");
}

#[test]
fn a_pin_set_aside_before_the_update_is_imported_as_it_is() {
    let (device, _words) = Device::created();
    write(&device, &live("set aside"));
    let bytes = fs::read(pin_file(&device)).unwrap();
    fs::remove_file(pin_file(&device)).unwrap();
    let kept = device.manager.paths.kept().join(format!("pins-{ID}-1.wa"));
    fsx::write_atomic(&kept, &bytes).unwrap();
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(
        !kept.exists(),
        "imported, so Remove-old no longer waits for it"
    );
    assert!(pin_file(&device).exists(), "stored in the vault again");
    assert!(held(&device), "and held");
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_pin_set_aside_that_lost_becomes_a_copy_and_is_not_unreadable() {
    let (device, _words) = Device::created();
    write(&device, &placed("first", 7, 8));
    let first = fs::read(pin_file(&device)).unwrap();
    fs::remove_file(pin_file(&device)).unwrap();
    device.ask(&LockVault).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    write(&device, &live("second"));
    device.ask(&LockVault).unwrap();
    let kept = device.manager.paths.kept().join(format!("pins-{ID}-1.wa"));
    fsx::write_atomic(&kept, &first).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "the losing version is no longer set aside"
    );
    assert!(held(&device), "the newer pin stays held");
    assert_eq!(flagged(&device), 1, "the losing version is a conflict copy");
    let copies = conflict_copies(&device);
    assert_eq!(copies[0]["label"], "first", "the copy holds the lost label");
    assert_eq!(
        (copies[0]["x"].clone(), copies[0]["y"].clone()),
        (serde_json::json!(7), serde_json::json!(8)),
        "and its place"
    );
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}

#[test]
fn a_removal_set_aside_keeps_the_live_pin_it_did_not_see() {
    let (device, _words) = Device::created();
    write(&device, &live("held"));
    let live_bytes = fs::read(pin_file(&device)).unwrap();
    fs::remove_file(pin_file(&device)).unwrap();
    device.ask(&LockVault).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    write(&device, &marker());
    let marker_bytes = fs::read(pin_file(&device)).unwrap();
    device.ask(&LockVault).unwrap();
    fsx::write_atomic(&pin_file(&device), &live_bytes).unwrap();
    let kept = device.manager.paths.kept().join(format!("pins-{ID}-1.wa"));
    fsx::write_atomic(&kept, &marker_bytes).unwrap();
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    assert!(!kept.exists(), "the removal imported");
    assert!(!held(&device), "the pin is removed");
    assert!(
        files_under(&device.manager.paths.kept()).is_empty(),
        "nothing is set aside"
    );
    assert_eq!(flagged(&device), 1, "the live pin it did not see is a copy");
    assert_eq!(
        conflict_copies(&device)[0]["label"],
        "held",
        "the copy holds its label"
    );
    assert_eq!(
        device.ask(&UnreadableVersions).unwrap(),
        0,
        "not unreadable"
    );
}
