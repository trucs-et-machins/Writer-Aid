//! A gone image marker reaches the other device and nothing comes back (ADR 0027): the
//! deletion of one image travels; another image on the same device stays.

use wa_api::LockVault;
use wa_domain::Id;
use wa_vault::{ObjectKind, read_stored, write_new_object};

use super::super::Device;
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::flow::three;
use super::images::open;
use super::sync;
use crate::tests::PASSPHRASE;

/// The state of the image's metadata on a device, as its own folder holds it.
fn state_on(device: &Device, id: [u8; 16]) -> Option<String> {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    let object = Id::<()>::from_bytes(id);
    let found = read_stored(&vault, ObjectKind::Attachment, &object).unwrap();
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&found?).ok()?;
    json.get("state")
        .and_then(|s| s.as_str())
        .map(str::to_owned)
}

/// Writes the metadata `state` of image `id` and, when `blob`, its bytes, on a device.
fn image_on(device: &Device, id: [u8; 16], state: &str, blob: bool) {
    device.ask(&LockVault).unwrap();
    let vault = open(device, PASSPHRASE);
    let object = Id::<()>::from_bytes(id);
    let meta = format!(r#"{{"state":"{state}","name":"Map","id":"{object}"}}"#);
    vault
        .write(ObjectKind::Attachment, &object, meta.as_bytes())
        .unwrap();
    if blob && !vault.holds_file(ObjectKind::Blob, &object) {
        write_new_object(&vault, ObjectKind::Blob, &object, b"picture bytes").unwrap();
    }
    drop(vault);
    unlock(device, PASSPHRASE).unwrap();
}

#[test]
fn a_gone_image_marker_reaches_the_other_device_and_nothing_comes_back() {
    let cloud = Cloud::default();
    let (laptop, phone, _tablet) = three(&cloud);
    let gone = [5; 16];
    let kept = [6; 16];
    image_on(&laptop, gone, "live", true);
    image_on(&laptop, kept, "live", true);
    for device in [&laptop, &phone] {
        sync(device, &cloud);
    }
    image_on(&laptop, gone, "gone", false);
    for _ in 0..2 {
        for device in [&laptop, &phone] {
            sync(device, &cloud);
        }
    }
    assert_eq!(
        state_on(&phone, gone).as_deref(),
        Some("gone"),
        "the marker arrived"
    );
    assert_eq!(
        state_on(&laptop, gone).as_deref(),
        Some("gone"),
        "and stayed"
    );
    assert_eq!(
        state_on(&phone, kept).as_deref(),
        Some("live"),
        "the other image stays"
    );
    sync(&phone, &cloud);
    sync(&laptop, &cloud);
    assert_eq!(
        state_on(&laptop, gone).as_deref(),
        Some("gone"),
        "nothing came back"
    );
}
