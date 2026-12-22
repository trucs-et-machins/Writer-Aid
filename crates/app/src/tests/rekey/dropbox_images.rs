//! `rekey.remove_old` over a Dropbox place (ADR 0027): the shared listing is read through the
//! real Dropbox remote, from the in-memory fake of `dropbox_http.rs`.

use std::fs;

use wa_api::{ApiError, RemoveOldRefusal, RemoveOldVault};
use wa_domain::Id;
use wa_sync::dropbox::{DropboxRemote, RefreshToken};
use wa_vault::Vault;

use super::super::Device;
use super::super::remote::{Cloud, TOKEN};
use super::dropbox_http::FakeDropbox;
use super::images::{IMAGE, rekeyed};

/// A fake Dropbox App folder holding the place's files as `cloud` has them.
fn place(cloud: &Cloud, page: usize) -> FakeDropbox {
    let fake = FakeDropbox::new(page);
    for (path, bytes) in cloud.raw() {
        fake.store(&path, &bytes);
    }
    fake
}

/// Makes `device` sync with the fake folder, as a Dropbox remote of the app's own.
fn link(device: &Device, fake: &FakeDropbox) {
    let token = RefreshToken::new(TOKEN.to_owned());
    let remote = DropboxRemote::new(fake.clone(), "syntheticappkey", token);
    device.manager.lock().live = Some(Box::new(remote));
}

/// Puts the image's files of the current generation of `device` into the place's folder of
/// that generation (`v3/<vault id>/`), where a sync that brought them would.
fn place_image(device: &Device, fake: &FakeDropbox) {
    let id = Vault::read_header(&device.manager.paths.vault())
        .unwrap()
        .vault_id();
    let place = format!("v3/{id}");
    let object = Id::<()>::from_bytes(IMAGE);
    for folder in ["attachments", "blobs"] {
        let name = format!("{object}.wa");
        let bytes = fs::read(device.manager.paths.vault().join(folder).join(&name)).unwrap();
        fake.store(&format!("{place}/{folder}/{name}"), &bytes);
    }
}

#[test]
fn an_image_missing_from_the_dropbox_listing_refuses_remove_old() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let fake = place(&cloud, 2);
    link(&laptop, &fake);
    let refused = laptop.ask(&RemoveOldVault).unwrap_err();
    assert_eq!(
        refused,
        ApiError::RemoveOld(RemoveOldRefusal::NotCopied { count: 1 }),
        "the folder does not list the image: it is not copied yet"
    );
}

#[test]
fn an_image_on_a_later_listing_page_is_found_and_not_missing() {
    let cloud = Cloud::default();
    let (laptop, _phone, _tablet) = rekeyed(&cloud, "live", |_| {});
    let fake = place(&cloud, 2);
    place_image(&laptop, &fake);
    link(&laptop, &fake);
    let removed = laptop.ask(&RemoveOldVault);
    assert!(removed.is_ok(), "the image is listed: {removed:?}");
    assert!(
        fake.continued() > 0,
        "the listing went on past its first page"
    );
}
