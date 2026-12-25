//! Pin records travel like relationships (ADR 0029): a record this build reads is kept as it
//! arrived, one with values out of range or an unknown state is kept byte for byte, and a
//! marker reaches the other device. Nothing here creates a pin.

use wa_api::{LockVault, SyncNow};
use wa_domain::Id;
use wa_vault::ObjectKind;

use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

const PIN: &str = "0123456789abcdefghjkmnpqrs";

/// A pin written by a newer or an odd build: position 10 001, a label past 80 characters,
/// and a key this build does not know.
const ODD: &str = r#"{"state":"live","id":"0123456789abcdefghjkmnpqrs","map":"00000000000000000000000001",
    "page":"00000000000000000000000002","x":10001,"y":7500,
    "label":"a label that is longer than eighty characters, kept exactly as it arrived here",
    "created":1,"updated":2,"hue":"red"}"#;

const MARKER: &str = r#"{"state":"gone","id":"0123456789abcdefghjkmnpqrs","deleted":5}"#;

const LATER: &str =
    r#"{"state":"later","id":"0123456789abcdefghjkmnpqrs","map":"00000000000000000000000001"}"#;

/// The laptop made the demo vault; the phone joined it.
fn pair(cloud: &Cloud) -> (Device, Device) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone)
}

fn rounds(devices: &[&Device]) {
    for _ in 0..2 {
        for device in devices {
            device.ask(&SyncNow).unwrap();
        }
    }
}

fn write_raw(device: &Device, plain: &str) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(PIN).unwrap();
    vault.write(ObjectKind::Pin, &id, plain.as_bytes()).unwrap();
}

fn read_raw(device: &Device) -> Vec<u8> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(PIN).unwrap();
    let bytes = vault.read(ObjectKind::Pin, &id).unwrap();
    bytes.expect("a pin file").to_vec()
}

#[test]
fn an_odd_pin_reaches_the_other_device_as_it_was_written() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, ODD);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), ODD.as_bytes(), "kept whole");
    assert!(cloud.files().keys().any(|path| path.starts_with("pins/")));
}

#[test]
fn a_pin_in_a_state_this_build_does_not_know_reaches_the_other_device_unchanged() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, LATER);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), LATER.as_bytes(), "kept");
}

#[test]
fn a_marker_reaches_the_other_device() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_raw(&laptop, MARKER);
    rounds(&[&laptop, &phone]);
    assert_eq!(read_raw(&phone), MARKER.as_bytes());
}

/// The id a pin file is named by; the test files are fixed, so a bad name is a bug here.
fn file_id(file: &str) -> Id<()> {
    let Ok(id) = Id::<()>::parse(file) else {
        panic!("a pin file name");
    };
    id
}

/// Writes `plain` as the pin file named `file`, whatever id its record says.
fn write_at(device: &Device, file: &str, plain: &[u8]) -> Result<(), wa_vault::VaultError> {
    with_vault(device, |vault| {
        vault.write(ObjectKind::Pin, &file_id(file), plain)
    })
}

fn read_at(device: &Device, file: &str) -> Option<Vec<u8>> {
    with_vault(device, |vault| {
        match vault.read(ObjectKind::Pin, &file_id(file)) {
            Ok(found) => found.map(|bytes| bytes.to_vec()),
            Err(err) => panic!("the pin file reads: {err}"),
        }
    })
}

/// Runs `run` on the vault of an unlocked device.
fn with_vault<T>(device: &Device, run: impl FnOnce(&wa_vault::Vault) -> T) -> T {
    let mut inner = device.manager.lock();
    let Some(open) = inner.session.unlocked_mut() else {
        panic!("the device is unlocked");
    };
    run(open.vault())
}

fn unreadable(device: &Device) -> u32 {
    let mut inner = device.manager.lock();
    inner.session.unlocked_mut().unwrap().unreadable_files()
}

/// A pin whose record says id `B`, written under the file of id `A`.
const OTHER_ID: &str = "0123456789abcdefghjkmnpqrt";
/// A relationship-shaped record, filed under the pin folder.
const RELATION_SHAPED: &str = r#"{"state":"live","id":"0123456789abcdefghjkmnpqrv","from":"00000000000000000000000001","to":"00000000000000000000000002","label":"mentor of","back":"student of","created":1,"updated":2}"#;
const FAR_X: &str = r#"{"state":"live","id":"0123456789abcdefghjkmnpqrs","map":"00000000000000000000000001","page":"00000000000000000000000002","x":70000,"y":1,"created":1,"updated":2}"#;

#[test]
fn a_pin_under_another_id_or_a_relation_shape_is_kept_and_counted() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let by_b = format!(
        r#"{{"state":"live","id":"{OTHER_ID}","map":"00000000000000000000000001","page":"00000000000000000000000002","x":1,"y":1,"created":1,"updated":2}}"#
    );
    write_at(&laptop, PIN, by_b.as_bytes()).unwrap();
    write_at(
        &laptop,
        "0123456789abcdefghjkmnpqrv",
        RELATION_SHAPED.as_bytes(),
    )
    .unwrap();
    rounds(&[&laptop, &phone]);
    assert!(unreadable(&phone) >= 2, "both skipped and counted");
    assert_eq!(
        read_at(&phone, PIN).as_deref(),
        Some(by_b.as_bytes()),
        "kept"
    );
    assert_eq!(
        read_at(&phone, "0123456789abcdefghjkmnpqrv").as_deref(),
        Some(RELATION_SHAPED.as_bytes()),
        "kept, not overwritten"
    );
}

#[test]
fn a_position_beyond_u16_is_kept_and_counted() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    write_at(&laptop, PIN, FAR_X.as_bytes()).unwrap();
    rounds(&[&laptop, &phone]);
    assert!(unreadable(&phone) >= 1, "counted, not a panic");
    assert_eq!(
        read_at(&phone, PIN).as_deref(),
        Some(FAR_X.as_bytes()),
        "kept"
    );
}

#[test]
fn a_ten_thousand_character_label_reads() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let label = "x".repeat(10_000);
    let text = format!(
        r#"{{"state":"live","id":"{PIN}","map":"00000000000000000000000001","page":"00000000000000000000000002","x":5,"y":5,"label":"{label}","created":1,"updated":2}}"#
    );
    write_at(&laptop, PIN, text.as_bytes()).unwrap();
    rounds(&[&laptop, &phone]);
    assert_eq!(unreadable(&phone), 0, "reads");
    assert_eq!(
        read_at(&phone, PIN).as_deref(),
        Some(text.as_bytes()),
        "kept"
    );
}

#[test]
fn a_pin_over_the_attachment_cap_is_refused_before_it_is_written() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud);
    let big = vec![b'x'; (64 << 10) + 1];
    assert!(write_at(&laptop, PIN, &big).is_err(), "refused");
    assert_eq!(read_at(&laptop, PIN), None, "nothing written");
}

/// A file over the pin cap, written on disk by another device: its length alone is over it.
fn over_cap_on_disk(device: &Device) -> Vec<u8> {
    let mut inner = device.manager.lock();
    let Some(open) = inner.session.unlocked_mut() else {
        panic!("the device is unlocked");
    };
    let dir = open.vault().dir().join("pins");
    std::fs::create_dir_all(&dir).unwrap();
    let bytes = vec![0_u8; wa_vault::envelope_max(ObjectKind::Pin) + 1];
    wa_vault::fsx::write_atomic(&dir.join(format!("{PIN}.wa")), &bytes).unwrap();
    bytes
}

fn disk_bytes(device: &Device) -> Vec<u8> {
    let mut inner = device.manager.lock();
    let Some(open) = inner.session.unlocked_mut() else {
        panic!("the device is unlocked");
    };
    std::fs::read(open.vault().dir().join("pins").join(format!("{PIN}.wa"))).unwrap()
}

#[test]
fn a_pin_file_over_the_cap_is_refused_on_unlock_and_kept() {
    let cloud = Cloud::default();
    let (_laptop, phone) = pair(&cloud);
    let bytes = over_cap_on_disk(&phone);
    phone.ask(&LockVault).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    assert!(unreadable(&phone) >= 1, "refused and counted");
    assert_eq!(disk_bytes(&phone), bytes, "kept byte for byte");
}

#[test]
fn a_pin_file_over_the_cap_from_another_device_is_refused_on_a_sync_round() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let bytes = over_cap_on_disk(&laptop);
    rounds(&[&laptop, &phone]);
    assert!(unreadable(&phone) >= 1, "refused and counted");
    assert_eq!(disk_bytes(&phone), bytes, "kept byte for byte");
}
