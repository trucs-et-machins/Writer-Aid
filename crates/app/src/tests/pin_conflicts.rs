//! Two devices move, or remove, the same pin (CONTRACT "Pins in sync", ADR 0029). Each test
//! runs real sync rounds between the devices and reads the map with `map.get`.

use serde_json::{Value, json};
use wa_api::{ApiError, SyncNow};

use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

mod copies;
mod dealt;
mod more;

/// Sends a workspace call to the open device, as the UI does (the switch only gates `pin.save`
/// through the API, so the workspace is reached directly).
pub(super) fn call(device: &Device, name: &str, args: Value) -> Result<Value, ApiError> {
    call_at(device, name, args, 1_000)
}

/// Sends a workspace call at the clock time `millis`, so that two devices' saves differ.
pub(super) fn call_at(
    device: &Device,
    name: &str,
    args: Value,
    millis: i64,
) -> Result<Value, ApiError> {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let request = wa_api::Request {
        name: name.to_owned(),
        args,
    };
    open.workspace
        .handle(&request, wa_domain::Timestamp::from_millis(millis))
}

/// The laptop made the vault and shares a map and a character page with the phone.
fn pair(cloud: &Cloud) -> (Device, Device, Value, Value) {
    let (laptop, _words) = Device::created();
    cloud.link(&laptop).unwrap();
    let map = call(
        &laptop,
        "page.create",
        json!({"kind": "map", "title": "Quay", "parent": null, "after": null}),
    )
    .unwrap();
    let spot = call(
        &laptop,
        "page.create",
        json!({"kind": "character", "title": "Maren", "parent": null, "after": null}),
    )
    .unwrap();
    let phone = Device::new(Fence::Dev);
    cloud.link(&phone).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    (laptop, phone, map, spot)
}

/// One sync round, which must finish idle: a refused round fails the test.
pub(super) fn sync(device: &Device) {
    let status = device.ask(&SyncNow).unwrap();
    assert_eq!(status.phase, wa_api::SyncPhase::Idle, "the round finished");
}

/// Sends a sync from each device, twice: enough for the copies to reach both.
pub(super) fn settle(devices: &[&Device]) {
    for _ in 0..2 {
        for device in devices {
            sync(device);
        }
    }
}

/// The pin `map.get` shows for `map`, as `(id, x, y, conflict)`, sorted.
pub(super) fn shown(device: &Device, map: &Value) -> Vec<(String, u64, u64, bool)> {
    let view = call(device, "map.get", json!({"id": map})).unwrap();
    let mut pins: Vec<_> = view["pins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pin| {
            (
                pin["id"].as_str().unwrap().to_owned(),
                pin["x"].as_u64().unwrap(),
                pin["y"].as_u64().unwrap(),
                pin["conflict"].as_bool().unwrap(),
            )
        })
        .collect();
    pins.sort();
    pins
}

/// The positions of `pins`, sorted, so that a test can check where each version sits.
pub(super) fn spots(pins: &[(String, u64, u64, bool)]) -> Vec<(u64, u64)> {
    let mut spots: Vec<_> = pins.iter().map(|pin| (pin.1, pin.2)).collect();
    spots.sort_unstable();
    spots
}

/// The draft `map.get` shows for pin `id`, as the writer started from it.
fn draft_of(device: &Device, map: &Value, id: &str) -> Value {
    let view = call(device, "map.get", json!({"id": map})).unwrap();
    let pin = view["pins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pin| pin["id"] == id)
        .unwrap();
    json!({"map": map, "page": pin["page"], "x": pin["x"], "y": pin["y"], "label": pin["label"]})
}

/// Moves pin `id` to (`x`, `y`) from the draft `device` shows for it.
pub(super) fn move_pin(device: &Device, map: &Value, id: &str, x: u64, y: u64) {
    move_pin_at(device, map, id, (x, y), 1_000);
}

/// Moves pin `id` to (`x`, `y`) at the clock time `millis`.
pub(super) fn move_pin_at(device: &Device, map: &Value, id: &str, at: (u64, u64), millis: i64) {
    let (x, y) = at;
    let base = draft_of(device, map, id);
    let mut draft = base.clone();
    draft["x"] = json!(x);
    draft["y"] = json!(y);
    call_at(
        device,
        "pin.save",
        json!({"id": id, "base": base, "draft": draft}),
        millis,
    )
    .unwrap();
}

/// Places a pin on the laptop, and lets the phone have it.
pub(super) fn placed(cloud: &Cloud) -> (Device, Device, Value, String) {
    let (laptop, phone, map, spot) = pair(cloud);
    let draft = json!({"map": map, "page": spot, "x": 10, "y": 10, "label": "Quay"});
    let id = call(
        &laptop,
        "pin.save",
        json!({"id": null, "base": null, "draft": draft}),
    )
    .unwrap()
    .as_str()
    .unwrap()
    .to_owned();
    settle(&[&laptop, &phone]);
    (laptop, phone, map, id)
}

/// Removes pin `id` on `device`, writing its marker.
pub(super) fn remove_pin(device: &Device, id: &str) {
    let args = json!({"id": id, "base": base_of(device, id)});
    call(device, "pin.remove", args).unwrap();
}

/// What `device` holds for the pin `id`, as the base of a change or removal.
pub(super) fn base_of(device: &Device, id: &str) -> Value {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let key = serde_json::from_value(json!(id)).unwrap();
    let pin = open.workspace.pins().get(key).unwrap().clone();
    json!({"map": pin.map, "page": pin.page, "x": pin.x, "y": pin.y, "label": pin.label})
}

/// The uploads the cloud took for pin files, so far.
pub(super) fn pin_uploads(cloud: &Cloud) -> usize {
    cloud
        .log()
        .iter()
        .filter(|(op, path)| op != "list" && path.contains("pins/"))
        .count()
}

/// The id of the one pin with `conflict` set, as `map.get` shows it.
fn copy_of(device: &Device, map: &Value) -> String {
    let view = call(device, "map.get", json!({"id": map})).unwrap();
    let copies: Vec<_> = view["pins"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|pin| pin["conflict"] == true)
        .collect();
    assert_eq!(copies.len(), 1, "one copy");
    copies[0]["id"].as_str().unwrap().to_owned()
}

/// The copies on `device`: pins flagged `conflict`.
pub(super) fn copies(device: &Device, map: &Value) -> usize {
    shown(device, map).iter().filter(|pin| pin.3).count()
}

/// The bytes of the pin file `id` on `device`, as sealed on disk.
fn pin_file_bytes(device: &Device, id: &str) -> Vec<u8> {
    std::fs::read(device.vault_dir().join(format!("pins/{id}.wa"))).unwrap()
}

/// The stored plain text of the pin `id` on `device`.
fn stored_text(device: &Device, id: &str) -> String {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let key = wa_domain::Id::<()>::parse(id).unwrap();
    let bytes = vault
        .read(wa_vault::ObjectKind::Pin, &key)
        .unwrap()
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}
