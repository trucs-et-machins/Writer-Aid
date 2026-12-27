//! `image.import` and `image.get` in a real session on a synthetic vault: the switch, the token,
//! the lock during cleaning, the two writes, and the checks on read. No picture leaves a folder
//! of the test's own.

use std::fs;

use wa_api::{ApiError, DropImage, GetImage, ImagePick, ImportImage, ImportedImage};
use wa_domain::{Attachment, AttachmentRecord, Id};
use wa_vault::{ObjectKind, Zeroizing, read_stored};

use super::Device;
use crate::attachments::base64;
use crate::attachments::calls::{get, import};
use crate::attachments::import::prepare;
use crate::attachments::read::sha256_hex;
use crate::load::Object;
use crate::shell::pick_image::run;

/// A 4 by 4 synthetic PNG, in RGB.
pub(super) fn png() -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, 4, 4);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("header");
    writer
        .write_image_data(&[200_u8, 30, 30].repeat(16))
        .expect("pixels");
    writer.finish().expect("finished");
    bytes
}

/// Picks `bytes` in `device` and returns the token.
pub(super) fn pick(device: &Device, bytes: Vec<u8>) -> String {
    match run(&device.manager, || Ok(Some(Zeroizing::new(bytes)))).expect("picked") {
        ImagePick::Picked { token } => token,
        ImagePick::Cancelled => panic!("expected a picture"),
    }
}

/// The folder of the open vault's blobs.
pub(super) fn blobs(device: &Device) -> std::path::PathBuf {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().expect("open");
    open.vault().dir().join("blobs")
}

/// The number of files in the blob folder; zero when there is none.
pub(super) fn blob_count(device: &Device) -> usize {
    fs::read_dir(blobs(device)).map_or(0, Iterator::count)
}

/// The pictures the open session counts as pending writes.
pub(super) fn pending(device: &Device) -> u32 {
    let mut inner = device.manager.lock();
    inner
        .session
        .unlocked_mut()
        .expect("open")
        .workspace
        .store()
        .pending()
}

/// Overwrites the record of picture `id` with `record`, then tells the session that sync did.
pub(super) fn rewrite_record(device: &Device, id: [u8; 16], record: &AttachmentRecord) {
    let bytes = record.write().expect("encodes");
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().expect("open");
    open.vault()
        .write(ObjectKind::Attachment, &Id::<()>::from_bytes(id), &bytes)
        .expect("written");
    assert!(open.fold(Object {
        kind: ObjectKind::Attachment,
        id,
    }));
}

/// The live record of the picture `id` as it stands in the session.
pub(super) fn record_of(device: &Device, id: [u8; 16]) -> Attachment {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().expect("open");
    match open.images.get(&id) {
        Some(AttachmentRecord::Live(picture)) => (**picture).clone(),
        _ => panic!("a live record"),
    }
}

/// Imports a picture picked in `device`, through the inner function (the switch is not reached).
pub(super) fn import_now(device: &Device) -> ImportedImage {
    let token = pick(device, png());
    import(
        &device.manager,
        &ImportImage {
            token,
            anyway: false,
        },
    )
    .expect("imported")
}

#[test]
fn the_import_call_is_open_to_the_writer_and_asks_about_older_devices_first() {
    let (device, _words) = Device::created();
    let token = pick(&device, png());
    let before = pending(&device);
    let asked = device.ask(&ImportImage {
        token: token.clone(),
        anyway: false,
    });
    assert!(
        matches!(&asked, Err(ApiError::OldDevices { devices }) if !devices.is_empty()),
        "{asked:?}"
    );
    assert_eq!(blob_count(&device), 0, "no blob written");
    assert_eq!(pending(&device), before, "nothing counted");
    let imported = device
        .ask(&ImportImage {
            token,
            anyway: true,
        })
        .expect("the picture is imported");
    assert_eq!((imported.width, imported.height), (4, 4));
    assert_eq!(blob_count(&device), 1, "one blob");
}

#[test]
fn an_import_stores_a_blob_and_a_record_and_reads_back() {
    let (device, _words) = super::image_gate::created_current();
    let before = pending(&device);
    let imported = import_now(&device);
    assert_eq!((imported.width, imported.height), (4, 4));
    assert_eq!(blob_count(&device), 1, "one blob");
    let record = record_of(&device, *imported.id.as_bytes());
    assert_eq!(record.mime, "image/png");
    assert_eq!(
        record.name.as_deref(),
        Some("Picture"),
        "no file name is kept"
    );
    assert_eq!(
        pending(&device),
        before + 3,
        "two picture files and this device's file (WB-59), three writes to sync"
    );
    let shown = get(&device.manager, &GetImage { id: imported.id }).expect("read");
    let stored = {
        let mut inner = device.manager.lock();
        let open = inner.session.unlocked_mut().expect("open");
        read_stored(open.vault(), ObjectKind::Blob, &imported.id)
            .expect("opens")
            .expect("there")
    };
    assert_eq!(shown.data, base64::encode(&stored));
    assert_eq!(shown.mime, "image/png");
    assert_eq!(record.sha256, sha256_hex(&stored));
    assert_eq!(record.bytes, u64::try_from(stored.len()).expect("fits"));
}

#[test]
fn a_token_is_used_up_by_an_import_and_by_a_drop() {
    let (device, _words) = super::image_gate::created_current();
    let token = pick(&device, png());
    import(
        &device.manager,
        &ImportImage {
            token: token.clone(),
            anyway: false,
        },
    )
    .expect("imported");
    let again = import(
        &device.manager,
        &ImportImage {
            token,
            anyway: false,
        },
    );
    assert!(matches!(
        again,
        Err(crate::error::AppError::Api(ApiError::TokenGone))
    ));
    let dropped = pick(&device, png());
    device.ask(&DropImage).expect("dropped");
    let gone = import(
        &device.manager,
        &ImportImage {
            token: dropped,
            anyway: false,
        },
    );
    assert!(matches!(
        gone,
        Err(crate::error::AppError::Api(ApiError::TokenGone))
    ));
}

#[test]
fn a_new_pick_replaces_the_picture_held_before() {
    let (device, _words) = super::image_gate::created_current();
    let first = pick(&device, png());
    let second = pick(&device, png());
    import(
        &device.manager,
        &ImportImage {
            token: first,
            anyway: false,
        },
    )
    .expect_err("the earlier pick is gone");
    import(
        &device.manager,
        &ImportImage {
            token: second,
            anyway: false,
        },
    )
    .expect("the new pick imports");
}

#[test]
fn a_picture_that_is_not_a_picture_is_refused_with_its_reason() {
    let refused = prepare(Zeroizing::new(b"not a picture at all".to_vec()), &|_| {});
    assert!(
        matches!(refused, Err(ApiError::Picture(_))),
        "a picture refusal"
    );
}
