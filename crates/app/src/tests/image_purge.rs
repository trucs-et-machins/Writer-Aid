//! Purging a picture with its map (ADR 0027, ADR 0029) in real sessions on synthetic vaults.
//! The calls go through `picture_purge::answer`, the handler behind the switch
//! (`story_maps`), so the tests reach it directly.

use wa_api::{
    ApiError, Call, CreatePage, GetImage, MapGet, MapSetImage, PictureState, PurgePage, Request,
    TrashPage,
};
use wa_domain::{Attachment, AttachmentRecord, Extra, Id, ImageId, PageId, Timestamp};
use wa_vault::{ObjectKind, write_new_object};

use super::Device;
use super::images_held::{file, installed, relock_and_unlock};
use crate::attachments::read::sha256_hex;
use crate::session::picture_purge;

/// The bytes a cleaned picture stands for in these tests.
const PICTURE: &[u8] = b"cleaned picture bytes";

/// Answers `call` as the session answers a call that can end a picture's use.
pub(super) fn inner<C: Call>(device: &Device, call: &C) -> Result<C::Reply, ApiError> {
    let reply = picture_purge::answer(&device.manager, &Request::new(call)?)?;
    serde_json::from_value(reply).map_err(|err| ApiError::Invalid(err.to_string()))
}

/// Trashes `page`, then purges it, as the writer does.
pub(super) fn purge(device: &Device, page: PageId) -> Result<(), ApiError> {
    device.ask(&TrashPage { id: page })?;
    inner(
        device,
        &PurgePage {
            id: page,
            seen: None,
        },
    )
}

/// The picture id `n` as the calls name it.
pub(super) fn image(n: u8) -> ImageId {
    Id::from_bytes([n; 16])
}

/// The live record of picture `n`, matching [`PICTURE`].
fn record(n: u8) -> Vec<u8> {
    let picture = Attachment {
        id: Some(image(n)),
        name: Some("Map".to_owned()),
        mime: "image/png".to_owned(),
        width: 1,
        height: 1,
        bytes: u64::try_from(PICTURE.len()).unwrap(),
        sha256: sha256_hex(PICTURE),
        created: Timestamp::from_millis(0),
        extra: Extra::new(),
    };
    AttachmentRecord::Live(Box::new(picture)).write().unwrap()
}

/// Stores picture `n` as a finished import does: its record, then its blob, then held here.
pub(super) fn store(device: &Device, n: u8) {
    file(device, [n; 16], &record(n));
    assert!(installed(device, [n; 16]), "the record reads");
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    write_new_object(open.vault(), ObjectKind::Blob, &image(n), PICTURE).unwrap();
    open.publish_picture([n; 16]);
}

/// Creates a map titled `title` with no picture.
pub(super) fn map(device: &Device, title: &str) -> PageId {
    let kind = "map".to_owned().try_into().unwrap();
    let call = CreatePage {
        kind,
        title: title.to_owned(),
        parent: None,
        after: None,
    };
    device.ask(&call).unwrap()
}

/// Sets picture `n` on map `page`, which had no picture.
pub(super) fn set(device: &Device, page: PageId, n: u8) {
    let call = MapSetImage {
        id: page,
        base: None,
        image: image(n),
    };
    inner(device, &call).unwrap();
}

/// The picture state a map shows, if it has a picture.
pub(super) fn shown(device: &Device, page: PageId) -> Option<PictureState> {
    let view = device.ask(&MapGet { id: page }).unwrap();
    view.picture.map(|picture| picture.state)
}

/// The length of blob `n` on disk, or `None` when there is no file.
pub(super) fn blob_len(device: &Device, n: u8) -> Option<usize> {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut()?;
    let plain = open
        .vault()
        .read(ObjectKind::Blob, &image(n))
        .unwrap_or(None);
    plain.map(|bytes| bytes.len())
}

/// Whether picture `n` reads here, with its bytes.
pub(super) fn readable(device: &Device, n: u8) -> bool {
    device.ask(&GetImage { id: image(n) }).is_ok()
}

#[test]
fn a_picture_another_map_names_survives_the_purge_of_one_map() {
    let (device, _words) = Device::created();
    store(&device, 1);
    let (first, second) = (map(&device, "First"), map(&device, "Second"));
    set(&device, first, 1);
    set(&device, second, 1);
    purge(&device, first).unwrap();
    assert_eq!(shown(&device, second), Some(PictureState::Here));
    assert_eq!(blob_len(&device, 1), Some(PICTURE.len()));
}

#[test]
fn a_picture_only_a_purged_map_named_is_removed_and_its_blob_emptied() {
    let (device, _words) = Device::created();
    store(&device, 2);
    let page = map(&device, "Alone");
    set(&device, page, 2);
    purge(&device, page).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(2) }),
        Err(ApiError::PictureRemoved)
    );
    assert_eq!(blob_len(&device, 2), Some(0), "emptied, still opens");
}

#[test]
fn trash_alone_never_purges_a_picture() {
    let (device, _words) = Device::created();
    store(&device, 3);
    let page = map(&device, "Trashed");
    set(&device, page, 3);
    device.ask(&TrashPage { id: page }).unwrap();
    assert!(readable(&device, 3));
    assert_eq!(blob_len(&device, 3), Some(PICTURE.len()));
}

#[test]
fn a_trashed_map_still_counts_as_a_use_of_its_picture() {
    let (device, _words) = Device::created();
    store(&device, 4);
    let (kept, trashed) = (map(&device, "Kept"), map(&device, "Trashed"));
    set(&device, kept, 4);
    set(&device, trashed, 4);
    device.ask(&TrashPage { id: trashed }).unwrap();
    purge(&device, kept).unwrap();
    assert!(readable(&device, 4), "the trashed map still uses it");
}

#[test]
fn a_picture_is_kept_while_a_file_of_the_vault_cannot_be_read() {
    let (device, _words) = Device::created();
    store(&device, 5);
    let page = map(&device, "Guarded");
    set(&device, page, 5);
    junk_page(&device, 6);
    relock_and_unlock(&device);
    purge(&device, page).unwrap();
    assert!(
        readable(&device, 5),
        "kept: a file that cannot be read may name it"
    );
}

#[test]
fn a_failed_purge_does_not_stop_the_map_purge_and_the_next_purge_call_retries_it() {
    let (device, _words) = Device::created();
    store(&device, 7);
    let (broken, other) = (map(&device, "Broken"), map(&device, "Other"));
    set(&device, broken, 7);
    file(&device, [7; 16], b"not a record at all");
    purge(&device, broken).unwrap();
    assert!(readable(&device, 7), "not purged yet");
    file(&device, [7; 16], &record(7));
    purge(&device, other).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(7) }),
        Err(ApiError::PictureRemoved)
    );
}

/// Stores a page of `n` that cannot be read, as a newer or damaged vault file would be.
fn junk_page(device: &Device, n: u8) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let id = Id::<()>::from_bytes([n; 16]);
    open.vault()
        .write(ObjectKind::Page, &id, b"not a page at all")
        .unwrap();
}
