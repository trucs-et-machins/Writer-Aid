//! A pin that reached the disk after its page was purged is swept at unlock (ADR 0029): it
//! becomes its marker. A conflict copy is kept as it is.

use serde_json::{Value, json};
use wa_api::{PurgePage, TrashPage};
use wa_domain::Id;
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::join::unlock;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

const PAGE: &str = "s_lamp";
const LATE: &str = "0123456789abcdefghjkmnpqrt";
const COPY: &str = "0123456789abcdefghjkmnpqrv";

/// A pin of the purged page, as a device that had not seen the purge wrote it. `conflict` is
/// written only when true (ADR 0029).
fn pin_bytes(id: &str, conflict: bool) -> Vec<u8> {
    let page = demo_page_id(PAGE);
    let mut pin = json!({"state": "live", "id": id, "map": "00000000000000000000000001",
        "page": page, "x": 1, "y": 2, "created": 1, "updated": 2});
    if conflict {
        pin["conflict"] = json!(true);
    }
    serde_json::to_vec(&pin).unwrap()
}

fn write_pin(device: &Device, file: &str, plain: &[u8]) {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(file).unwrap();
    vault.write(ObjectKind::Pin, &id, plain).unwrap();
}

fn read_pin(device: &Device, file: &str) -> Value {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let id = Id::<()>::parse(file).unwrap();
    let bytes = vault.read(ObjectKind::Pin, &id).unwrap();
    serde_json::from_slice(&bytes.expect("a pin file")).unwrap()
}

/// Purges the demo page, puts `file` on disk as a pin of it, then starts the app again and
/// unlocks it: the unlock is the only step that sees the pin after the purge.
fn unlocked_after_the_purge(file: &str, conflict: bool) -> Device {
    let (device, _words) = Device::created();
    let page = demo_page_id(PAGE);
    device.ask(&TrashPage { id: page }).unwrap();
    device
        .ask(&PurgePage {
            id: page,
            seen: None,
        })
        .unwrap();
    write_pin(&device, file, &pin_bytes(file, conflict));
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    device
}

#[test]
fn a_late_pin_of_a_purged_page_becomes_a_marker_at_unlock() {
    let device = unlocked_after_the_purge(LATE, false);
    assert_eq!(read_pin(&device, LATE)["state"], "gone");
}

#[test]
fn a_conflict_copy_of_a_purged_page_stays_live_at_unlock() {
    let device = unlocked_after_the_purge(COPY, true);
    let kept = read_pin(&device, COPY);
    assert_eq!(kept["state"], "live");
    assert_eq!(kept["conflict"], true);
}
