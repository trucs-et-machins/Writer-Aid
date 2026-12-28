//! What a purge leaves behind (ADR 0027): the write it counts for sync, the pictures below a
//! purged page, the queue kept across a lock, and `image.discard`.

use std::fs;

use wa_api::{
    ApiError, CreatePage, DiscardImage, GetImage, MapRemoveImage, PinDraft, PinSave, PurgePage,
    Request, TrashPage,
};
use wa_domain::{Id, PageId, Timestamp};
use wa_vault::ObjectKind;

use super::Device;
use super::image_purge::{blob_len, image, inner, map, purge, readable, set, store};
use super::images_held::relock_and_unlock;
use crate::attachments::queue::FILE;
use crate::session::pins::save_checked;

/// The writes waiting for sync, then forgets when the last one was.
fn forget_last_write(device: &Device) -> u32 {
    let mut inner = device.manager.lock();
    inner.sync.last_write = None;
    inner
        .session
        .unlocked_mut()
        .unwrap()
        .workspace
        .store()
        .pending()
}

/// The writes waiting for sync, and whether a write time was noted.
fn written(device: &Device) -> (u32, Option<Timestamp>) {
    let mut inner = device.manager.lock();
    let last = inner.sync.last_write;
    let open = inner.session.unlocked_mut().unwrap();
    (open.workspace.store().pending(), last)
}

/// A page of `kind` under `parent`.
fn page(device: &Device, kind: &str, parent: Option<PageId>) -> PageId {
    let call = CreatePage {
        kind: kind.to_owned().try_into().unwrap(),
        title: "Synthetic".to_owned(),
        parent,
        after: None,
    };
    device.ask(&call).unwrap()
}

/// Writes a page file that cannot be read, and answers its path.
fn junk_page(device: &Device) -> std::path::PathBuf {
    let id = Id::<()>::from_bytes([99; 16]);
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    open.vault()
        .write(ObjectKind::Page, &id, b"not a page at all")
        .unwrap();
    open.vault().dir().join("pages").join(format!("{id}.wa"))
}

#[test]
fn a_page_purge_notes_the_write_so_it_syncs_soon() {
    let (device, _words) = Device::created();
    let page = map(&device, "Gone");
    device.ask(&TrashPage { id: page }).unwrap();
    forget_last_write(&device);
    inner(
        &device,
        &PurgePage {
            id: page,
            seen: None,
        },
    )
    .unwrap();
    assert!(written(&device).1.is_some());
}

#[test]
fn a_pin_save_notes_the_write_so_it_syncs_soon() {
    let (device, _words) = Device::created();
    let (quay, spot) = (map(&device, "Quay"), page(&device, "character", None));
    let call = PinSave {
        id: None,
        base: None,
        draft: PinDraft {
            map: quay,
            page: spot,
            x: 1,
            y: 1,
            label: String::new(),
        },
        anyway: true,
    };
    forget_last_write(&device);
    save_checked(&device.manager, &call, &Request::new(&call).unwrap()).unwrap();
    assert!(written(&device).1.is_some());
}

#[test]
fn the_marker_and_the_emptied_blob_are_counted_as_writes() {
    let (device, _words) = Device::created();
    store(&device, 40);
    let before = forget_last_write(&device);
    inner(&device, &DiscardImage { id: image(40) }).unwrap();
    let (pending, last) = written(&device);
    assert_eq!(pending, before + 2);
    assert!(last.is_some());
}

#[test]
fn purging_a_folder_removes_the_pictures_of_the_maps_below_it() {
    let (device, _words) = Device::created();
    store(&device, 41);
    let folder = page(&device, "note", None);
    let nested = page(&device, "map", Some(folder));
    set(&device, nested, 41);
    purge(&device, folder).unwrap();
    assert_eq!(
        device.ask(&GetImage { id: image(41) }),
        Err(ApiError::PictureRemoved)
    );
    assert_eq!(blob_len(&device, 41), Some(0));
}

#[test]
fn a_blocked_purge_is_kept_across_a_lock_and_retried_at_unlock() {
    let (device, _words) = Device::created();
    store(&device, 42);
    let page = map(&device, "Blocked");
    set(&device, page, 42);
    let junk = junk_page(&device);
    relock_and_unlock(&device);
    purge(&device, page).unwrap();
    assert!(readable(&device, 42), "kept while a file cannot be read");
    fs::remove_file(junk).unwrap();
    relock_and_unlock(&device);
    assert_eq!(blob_len(&device, 42), Some(0), "purged at the unlock");
}

#[test]
fn a_damaged_queue_file_does_not_block_the_unlock() {
    let (device, _words) = Device::created();
    let file = device.manager.paths.local().join(FILE);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    wa_vault::fsx::write_atomic(&file, b"{ not a queue").unwrap();
    relock_and_unlock(&device);
    store(&device, 43);
    inner(&device, &DiscardImage { id: image(43) }).unwrap();
    assert_eq!(blob_len(&device, 43), Some(0));
}

#[test]
fn discard_leaves_a_picture_a_map_names() {
    let (device, _words) = Device::created();
    store(&device, 44);
    let page = map(&device, "Used");
    set(&device, page, 44);
    device.ask(&DiscardImage { id: image(44) }).unwrap();
    assert!(readable(&device, 44));
    let remove = MapRemoveImage {
        id: page,
        base: Some(image(44)),
    };
    inner(&device, &remove).unwrap();
    assert_eq!(blob_len(&device, 44), Some(0));
}

#[test]
fn a_page_purge_that_fails_part_way_still_releases_the_pictures_it_took() {
    let (device, _words) = Device::created();
    store(&device, 1);
    let on = map(&device, "Synthetic map");
    set(&device, on, 1);
    let below = page(&device, "note", Some(on));
    device.ask(&TrashPage { id: on }).unwrap();
    let file = device.vault_dir().join(format!("pages/{below}.wa"));
    fs::remove_file(&file).unwrap();
    fs::create_dir_all(&file).unwrap();
    let id = on;
    assert!(
        device.ask(&PurgePage { id, seen: None }).is_err(),
        "the note stays"
    );
    assert!(!readable(&device, 1), "the map is gone, and its picture");
}
