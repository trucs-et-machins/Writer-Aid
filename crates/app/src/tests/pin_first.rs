//! The device check on the first pin, through the inner `pin.save` (`session::pins::save_checked`):
//! an older device refuses it with nothing written; `anyway` passes it and is remembered; a
//! second pin and a vault with a picture are not asked.

use serde_json::{Value, json};
use wa_api::{ApiError, PinDraft, PinSave, Request};
use wa_domain::PageId;
use wa_vault::ObjectKind;

use super::Device;
use super::image_gate::{created_current, old_device};
use super::image_import::import_now;
use super::pin_conflicts::remove_pin;
use crate::session::pins::save_checked;

/// Sends a call to the open session's workspace.
fn call(device: &Device, name: &str, args: Value) -> Result<Value, ApiError> {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let request = Request {
        name: name.to_owned(),
        args,
    };
    open.workspace
        .handle(&request, wa_domain::Timestamp::from_millis(1_000))
}

/// A map page and a character page to pin.
pub(super) fn map_and_spot(device: &Device) -> (Value, Value) {
    let map = call(
        device,
        "page.create",
        json!({"kind": "map", "title": "Quay", "parent": null, "after": null}),
    )
    .unwrap();
    let spot = call(
        device,
        "page.create",
        json!({"kind": "character", "title": "Maren", "parent": null, "after": null}),
    )
    .unwrap();
    (map, spot)
}

/// Removes the demo's pins, so the vault starts with no live pin; their removal leaves markers.
pub(super) fn without_demo_pins(device: &Device) {
    for name in ["archive", "harbor", "maren"] {
        let page = wa_workspace::demo_page_id(name);
        let shown = call(device, "pin.on_page", json!({"page": page})).unwrap();
        for group in shown.as_array().unwrap() {
            for pin in group["pins"].as_array().unwrap() {
                remove_pin(device, pin["id"].as_str().unwrap());
            }
        }
    }
}

/// The page id a page call answered with.
fn page_id(value: &Value) -> PageId {
    serde_json::from_value(value.clone()).expect("a page id")
}

/// Saves a pin the way the session does after the switch: the device check, then the workspace.
pub(super) fn pin(
    device: &Device,
    map: &Value,
    spot: &Value,
    anyway: bool,
) -> Result<Value, ApiError> {
    let call = PinSave {
        id: None,
        base: None,
        draft: PinDraft {
            map: page_id(map),
            page: page_id(spot),
            x: 1,
            y: 1,
            label: "Quay".to_owned(),
        },
        anyway,
    };
    let request = Request::new(&call)?;
    save_checked(&device.manager, &call, &request)
}

/// How many pin files the open vault holds.
pub(super) fn pin_files(device: &Device) -> usize {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    wa_vault::stored_ids(open.vault(), ObjectKind::Pin)
        .unwrap()
        .len()
}

#[test]
fn an_older_device_refuses_the_first_pin_and_writes_nothing() {
    let (device, _words) = created_current();
    without_demo_pins(&device);
    let (map, spot) = map_and_spot(&device);
    let before = pin_files(&device);
    old_device(&device, "Old desk", Some("0.6.1"));
    let refused = pin(&device, &map, &spot, false);
    assert!(
        matches!(&refused, Err(ApiError::OldDevices { devices }) if devices.len() == 1),
        "{refused:?}"
    );
    assert_eq!(pin_files(&device), before, "no pin file written");
    assert_eq!(
        call(&device, "pin.on_page", json!({"page": spot})).unwrap(),
        json!([])
    );
}

#[test]
fn anyway_passes_the_first_pin_and_is_remembered() {
    let (device, _words) = created_current();
    without_demo_pins(&device);
    let (map, spot) = map_and_spot(&device);
    let before = pin_files(&device);
    old_device(&device, "Old desk", Some("0.6.1"));
    pin(&device, &map, &spot, true).expect("passes with anyway");
    assert_eq!(pin_files(&device), before + 1, "written after the choice");
    let vault = {
        let mut inner = device.manager.lock();
        inner.session.unlocked_mut().unwrap().vault().vault_id()
    };
    assert_eq!(
        device.manager.lock().settings.import_anyway,
        vec![vault],
        "remembered"
    );
}

#[test]
fn a_second_pin_is_not_asked() {
    let (device, _words) = created_current();
    without_demo_pins(&device);
    let (map, spot) = map_and_spot(&device);
    let before = pin_files(&device);
    pin(&device, &map, &spot, false).expect("the first pin, no older device yet");
    old_device(&device, "Old desk", Some("0.6.1"));
    pin(&device, &map, &spot, false).expect("the second pin is not asked");
    assert_eq!(pin_files(&device), before + 2);
}

#[test]
fn a_vault_with_a_picture_is_not_asked() {
    let (device, _words) = created_current();
    without_demo_pins(&device);
    let (map, spot) = map_and_spot(&device);
    import_now(&device);
    old_device(&device, "Old desk", Some("0.6.1"));
    pin(&device, &map, &spot, false).expect("a picture is already here");
}
