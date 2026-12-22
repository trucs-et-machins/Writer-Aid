//! The picture state the workspace holds (`map.get`, `map.set_image`): handed over at unlock,
//! after an import, after a sync round installs a record, and after a gone marker arrives.
//! Records only: the blob is never opened to answer.

use serde_json::{Value, json};
use wa_api::{ApiError, Request};
use wa_domain::{Id, Timestamp};
use wa_vault::ObjectKind;

use super::Device;
use super::image_gate::created_current;
use super::image_import::import_now;
use super::images_held::{file, gone, installed, junk_blob, live, relock_and_unlock};

/// Sends a call to the open session's workspace, as the app answers it inside.
pub(super) fn call(device: &Device, name: &str, args: Value) -> Result<Value, ApiError> {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let request = Request {
        name: name.to_owned(),
        args,
    };
    open.workspace
        .handle(&request, Timestamp::from_millis(1_000))
}

/// Writes a junk blob for picture `n` into the open vault.
pub(super) fn junk(device: &Device, n: [u8; 16]) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    junk_blob(open.vault(), n);
}

/// A map page with no picture.
pub(super) fn map(device: &Device) -> Value {
    call(
        device,
        "page.create",
        json!({"kind": "map", "title": "Harbour", "parent": null, "after": null}),
    )
    .unwrap()
}

/// The picture state `map.get` shows for `map`.
pub(super) fn shown(device: &Device, map: &Value) -> Value {
    call(device, "map.get", json!({"id": map})).unwrap()["picture"].clone()
}

#[test]
fn at_unlock_a_picture_is_here_from_its_record_without_opening_its_blob() {
    let (device, _words) = created_current();
    let n = [10; 16];
    file(&device, n, &live(n));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    let image = Id::<()>::from_bytes(n);
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": image}),
    )
    .unwrap();
    let picture = shown(&device, &page);
    assert_eq!(picture["state"], "here", "the junk blob is not opened");
    assert_eq!(picture["width"], 1);
}

#[test]
fn after_an_import_the_picture_is_here_and_can_be_set_on_a_map() {
    let (device, _words) = created_current();
    let imported = import_now(&device);
    let page = map(&device);
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": imported.id}),
    )
    .unwrap();
    let picture = shown(&device, &page);
    assert_eq!(picture["state"], "here");
    assert_eq!(
        (picture["width"].clone(), picture["height"].clone()),
        (json!(4), json!(4))
    );
}

#[test]
fn a_record_that_sync_installs_makes_the_picture_settable_only_then() {
    let (device, _words) = created_current();
    relock_and_unlock(&device);
    let page = map(&device);
    let n = [12; 16];
    let image = Id::<()>::from_bytes(n);
    let before = call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": image}),
    );
    assert_eq!(before, Err(ApiError::PictureNotHere));
    file(&device, n, &live(n));
    junk(&device, n);
    assert!(installed(&device, n));
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": image}),
    )
    .unwrap();
    assert_eq!(shown(&device, &page)["state"], "here");
}

#[test]
fn a_gone_marker_that_sync_installs_shows_the_picture_as_removed() {
    let (device, _words) = created_current();
    let n = [13; 16];
    file(&device, n, &live(n));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": Id::<()>::from_bytes(n)}),
    )
    .unwrap();
    assert_eq!(shown(&device, &page)["state"], "here");
    file(&device, n, &gone(n));
    assert!(installed(&device, n));
    assert_eq!(shown(&device, &page)["state"], "removed");
}

/// Tells the open session that sync installed the blob of `n`, as the sync does.
pub(super) fn installed_blob(device: &Device, n: [u8; 16]) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let object = crate::load::Object {
        kind: ObjectKind::Blob,
        id: n,
    };
    assert!(open.fold(object));
}

/// Deletes the blob file of `n`, as if it had not arrived.
fn remove_blob(device: &Device, n: [u8; 16]) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let file = open
        .vault()
        .dir()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(n)));
    std::fs::remove_file(file).unwrap();
}

#[test]
fn a_record_whose_blob_is_absent_is_not_yet_and_nothing_is_opened() {
    let (device, _words) = created_current();
    let n = [14; 16];
    file(&device, n, &live(n));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": Id::<()>::from_bytes(n)}),
    )
    .unwrap();
    assert_eq!(shown(&device, &page)["state"], "here");
    remove_blob(&device, n);
    relock_and_unlock(&device);
    assert_eq!(
        shown(&device, &page)["state"],
        "notYet",
        "record without blob"
    );
}

#[test]
fn a_blob_that_arrives_in_a_later_round_turns_the_picture_here() {
    let (device, _words) = created_current();
    let n = [15; 16];
    file(&device, n, &live(n));
    junk(&device, n);
    relock_and_unlock(&device);
    let page = map(&device);
    call(
        &device,
        "map.set_image",
        json!({"id": page, "base": null, "image": Id::<()>::from_bytes(n)}),
    )
    .unwrap();
    remove_blob(&device, n);
    relock_and_unlock(&device);
    assert_eq!(shown(&device, &page)["state"], "notYet");
    junk(&device, n);
    installed_blob(&device, n);
    assert_eq!(shown(&device, &page)["state"], "here", "the blob arrived");
}
