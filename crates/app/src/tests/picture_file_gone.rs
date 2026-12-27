//! `map.get` and `image.get` say the same about a picture whose blob file disappears and comes
//! back, whichever is asked first; a damaged blob that is gone is not here yet, not damaged.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use wa_api::{ApiError, GetImage, ImportedImage, Request};
use wa_vault::fsx::write_atomic;

use super::Device;
use super::image_gate::created_current;
use super::image_import::{blobs, import_now};
use super::images_held::{file, gone, installed, relock_and_unlock};
use super::picture_facts::{call, map};

/// The state `map.get` answers for `page`, asked as the UI does.
fn on_map(device: &Device, page: &Value) -> Value {
    let request = Request {
        name: "map.get".to_owned(),
        args: json!({"id": page}),
    };
    device.manager.handle(request).unwrap()["picture"]["state"].clone()
}

/// What `image.get` answers, in the words of `map.get`.
fn read(device: &Device, image: &ImportedImage) -> &'static str {
    match device.ask(&GetImage { id: image.id }) {
        Ok(_) => "here",
        Err(ApiError::PictureNotHere) => "notYet",
        Err(ApiError::PictureRemoved) => "removed",
        Err(ApiError::PictureDamaged) => "damaged",
        Err(other) => panic!("{other:?}"),
    }
}

/// A map with an imported picture, and the blob file with its good bytes.
fn mapped() -> (Device, Value, ImportedImage, PathBuf, Vec<u8>) {
    let (device, _words) = created_current();
    let image = import_now(&device);
    let page = map(&device);
    let set = json!({"id": page, "base": null, "image": image.id});
    call(&device, "map.set_image", set).unwrap();
    let blob = blobs(&device).join(format!("{}.wa", image.id));
    let good = fs::read(&blob).unwrap();
    (device, page, image, blob, good)
}

/// Damages the blob and lets a read find out.
fn damage(device: &Device, page: &Value, image: &ImportedImage, blob: &Path) {
    write_atomic(blob, b"junk").unwrap();
    assert_eq!(read(device, image), "damaged");
    assert_eq!(on_map(device, page), "damaged");
}

#[test]
fn a_damaged_blob_that_is_gone_is_not_here_yet_in_both_calls_and_comes_back_good() {
    for map_first in [true, false] {
        let (device, page, image, blob, good) = mapped();
        damage(&device, &page, &image, &blob);
        let both = |want: &str| {
            if map_first {
                assert_eq!(on_map(&device, &page), want, "map.get first");
            }
            assert_eq!(read(&device, &image), want, "image.get");
            assert_eq!(on_map(&device, &page), want, "map.get");
        };
        fs::remove_file(&blob).unwrap();
        both("notYet");
        write_atomic(&blob, &good).unwrap();
        both("here");
    }
}

#[test]
fn image_get_alone_publishes_that_the_file_is_gone() {
    let (device, page, image, blob, _good) = mapped();
    damage(&device, &page, &image, &blob);
    fs::remove_file(&blob).unwrap();
    assert_eq!(read(&device, &image), "notYet");
    let held = super::picture_facts::shown(&device, &page);
    assert_eq!(held["state"], "notYet", "without the recheck of map.get");
}

#[test]
fn a_blob_that_comes_back_damaged_is_found_damaged_again() {
    let (device, page, image, blob, _good) = mapped();
    damage(&device, &page, &image, &blob);
    fs::remove_file(&blob).unwrap();
    assert_eq!(on_map(&device, &page), "notYet");
    write_atomic(&blob, b"junk").unwrap();
    assert_eq!(on_map(&device, &page), "here", "not opened yet");
    assert_eq!(read(&device, &image), "damaged");
    assert_eq!(on_map(&device, &page), "damaged");
}

#[test]
fn a_removed_picture_is_removed_whatever_the_mark_or_the_file_says() {
    let (device, page, image, blob, _good) = mapped();
    damage(&device, &page, &image, &blob);
    let id = *image.id.as_bytes();
    file(&device, id, &gone(id));
    assert!(installed(&device, id));
    for _ in 0..2 {
        assert_eq!(on_map(&device, &page), "removed");
        assert_eq!(read(&device, &image), "removed");
        let _maybe_gone = fs::remove_file(&blob);
    }
}

#[test]
fn a_picture_folder_that_cannot_be_listed_shows_the_picture_as_not_here_yet_in_both_calls() {
    let (device, page, image, _blob, _good) = mapped();
    let folder = device.vault_dir().join("attachments");
    fs::remove_dir_all(&folder).unwrap();
    write_atomic(&folder, b"not a folder").unwrap();
    relock_and_unlock(&device);
    assert_eq!(on_map(&device, &page), "notYet");
    assert_eq!(read(&device, &image), "notYet");
    assert_eq!(on_map(&device, &page), "notYet");
}
