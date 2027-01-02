//! The folder calls of a phone: what may be looked at, used and made.

use std::fs;

use wa_api::{ApiError, BrowseFolders, FolderView, GetStorageAccess, MakeFolder, StorageAccess};

use super::Device;
use super::phone_fake::{Phone, text};
use crate::fence::Fence;

fn phone_device() -> (Device, Phone) {
    let (device, phone) = (Device::new(Fence::Dev), Phone::new());
    phone.hand_to(&device);
    (device, phone)
}

fn browse(device: &Device, path: impl Into<Option<String>>) -> Result<FolderView, ApiError> {
    device.ask(&BrowseFolders { path: path.into() })
}

fn make(device: &Device, inside: &str, name: &str) -> Result<FolderView, ApiError> {
    let (inside, name) = (inside.to_owned(), name.to_owned());
    device.ask(&MakeFolder { inside, name })
}

fn names(view: &FolderView) -> Vec<&str> {
    view.folders
        .iter()
        .map(|folder| folder.name.as_str())
        .collect()
}

#[test]
fn a_computer_needs_no_permission_and_has_no_browser() {
    let device = Device::new(Fence::Dev);
    let access = device.ask(&GetStorageAccess).unwrap();
    assert_eq!(access, StorageAccess::NotNeeded);
    let unlisted = browse(&device, None);
    assert!(
        matches!(unlisted, Err(ApiError::Unsupported(_))),
        "{unlisted:?}"
    );
    let refused = make(&device, "/tmp", "x");
    assert!(
        matches!(refused, Err(ApiError::Unsupported(_))),
        "{refused:?}"
    );
}

#[test]
fn a_silent_phone_is_never_said_to_have_access_off() {
    let (device, phone) = phone_device();
    assert_eq!(device.ask(&GetStorageAccess).unwrap(), StorageAccess::On);
    phone.set(StorageAccess::Off);
    assert_eq!(device.ask(&GetStorageAccess).unwrap(), StorageAccess::Off);
    phone.silence(true);
    let silent = device.ask(&GetStorageAccess).unwrap_err().to_string();
    assert!(silent.contains("did not answer"), "{silent}");
    let unlisted = browse(&device, None).unwrap_err().to_string();
    assert!(unlisted.contains("did not answer"), "{unlisted}");
}

#[test]
fn nothing_is_listed_or_made_while_access_is_off_or_too_old() {
    let (device, phone) = phone_device();
    let sync = phone.folder("Sync");
    for (access, word) in [(StorageAccess::Off, "off"), (StorageAccess::TooOld, "11")] {
        phone.set(access);
        for refused in [browse(&device, sync.clone()), make(&device, &sync, "new")] {
            let why = refused.unwrap_err();
            assert!(
                matches!(&why, ApiError::Invalid(it) if it.contains(word)),
                "{why:?}"
            );
        }
    }
    assert!(!phone.own().join("Sync/new").exists(), "not made");
}

#[test]
fn a_listing_counts_only_if_access_was_on_before_and_after() {
    let (device, phone) = phone_device();
    let sync = phone.folder("Sync");
    phone.revoke_after(1);
    let why = browse(&device, sync).unwrap_err().to_string();
    assert!(why.contains("access is off"), "{why}");
}

#[test]
fn the_top_is_the_one_storage_or_the_list_of_them() {
    let (device, phone) = phone_device();
    phone.folder("b");
    let top = browse(&device, None).unwrap();
    assert_eq!(top.here.name, "Internal storage");
    assert_eq!(top.here.path, Some(text(&phone.own())));
    assert!(top.above.is_empty() && !top.usable, "{top:?}");
    assert_eq!(names(&top), ["b"]);
    phone.card_in(true);
    let list = browse(&device, None).unwrap();
    assert_eq!(
        (list.here.name.as_str(), list.here.path),
        ("This phone", None)
    );
    assert!(!list.usable && list.above.is_empty());
    assert_eq!(names_of(&list.folders), ["Internal storage", "SD card"]);
    let card = browse(&device, text(&phone.card())).unwrap();
    assert!(card.usable, "the top of a card can be shared");
    assert_eq!(card.above.len(), 1);
    assert_eq!(card.above[0].path, None);
    let own = browse(&device, text(&phone.own())).unwrap();
    assert!(!own.usable, "the top of the phone cannot");
}

fn names_of(folders: &[wa_api::FolderEntry]) -> Vec<&str> {
    folders.iter().map(|folder| folder.name.as_str()).collect()
}

#[test]
fn the_way_down_and_what_the_folder_shows() {
    let (device, phone) = phone_device();
    let book = phone.folder("Sync/Book");
    phone.folder("Sync/Book/.stfolder");
    let view = browse(&device, book.clone()).unwrap();
    let above: Vec<_> = view.above.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(above, ["Internal storage", "Sync"]);
    assert_eq!(view.here.name, "Book");
    assert!(view.usable && view.empty && view.signs.syncthing && !view.signs.vault);
    fs::create_dir_all(phone.own().join("Sync/Book/v3")).unwrap();
    wa_vault::fsx::write_atomic(&phone.own().join("Sync/Book/v3/vault.json"), b"{}").unwrap();
    let filled = browse(&device, book).unwrap();
    assert!(filled.signs.vault && !filled.empty, "{filled:?}");
    let parent = browse(&device, phone.folder("Sync")).unwrap();
    assert!(parent.folders[0].signs.vault && parent.folders[0].signs.syncthing);
    assert!(
        !parent.signs.syncthing,
        "a folder inside it is none of its own"
    );
}

#[test]
fn a_folder_inside_one_that_syncthing_keeps_is_kept_too() {
    let (device, phone) = phone_device();
    phone.folder("Sync/.stfolder");
    let inner = browse(&device, phone.folder("Sync/Books/Novel")).unwrap();
    assert!(inner.signs.syncthing, "{inner:?}");
    let outer = browse(&device, phone.folder("Sync")).unwrap();
    assert!(outer.folders[0].signs.syncthing, "{outer:?}");
    let other = browse(&device, phone.folder("Documents")).unwrap();
    assert!(!other.signs.syncthing, "{other:?}");
}

#[test]
fn hidden_and_closed_folders_are_neither_shown_nor_taken() {
    let (device, phone) = phone_device();
    for path in [
        ".secret/in",
        "Android/data/app",
        "Android/OBB/app",
        "Android/media",
        "Zeta",
        "alpha",
    ] {
        phone.folder(path);
    }
    wa_vault::fsx::write_atomic(&phone.own().join("a-file"), b"x").unwrap();
    let top = browse(&device, None).unwrap();
    assert_eq!(names(&top), ["alpha", "Android", "Zeta"]);
    let android = browse(&device, phone.folder("Android")).unwrap();
    assert_eq!(names(&android), ["media"]);
    assert!(!android.usable, "the Android folder itself");
    let own = text(&phone.own());
    let tries = [
        ".secret",
        ".secret/in",
        "Android/data",
        "android/DATA/app",
        "Android/OBB",
        "Zeta/../.secret",
        "..",
        "Zeta/../../outside",
    ];
    for bad in tries {
        let why = browse(&device, format!("{own}/{bad}"));
        assert!(matches!(why, Err(ApiError::Invalid(_))), "{bad}: {why:?}");
    }
    assert!(
        browse(&device, "/".to_owned()).is_err(),
        "outside every storage"
    );
    assert!(
        browse(&device, text(device.dir.path())).is_err(),
        "the app's data"
    );
    assert!(
        browse(&device, "Zeta".to_owned()).is_err(),
        "not a full path"
    );
    let missing = browse(&device, format!("{own}/gone"));
    assert!(missing.unwrap_err().to_string().contains("does not exist"));
}

#[cfg(unix)]
#[test]
fn links_are_not_listed_and_cannot_lead_outside() {
    let (device, phone) = phone_device();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), phone.own().join("way-out")).unwrap();
    let top = browse(&device, None).unwrap();
    assert_eq!(names(&top), Vec::<&str>::new());
    let followed = browse(&device, text(&phone.own().join("way-out")));
    assert!(followed.is_err(), "{followed:?}");
}

#[test]
fn a_new_folder_is_made_alone_with_a_plain_name() {
    let (device, phone) = phone_device();
    let own = text(&phone.own());
    let view = make(&device, &own, "  Book  ").unwrap();
    assert_eq!(
        (view.here.name.as_str(), view.empty, view.usable),
        ("Book", true, true)
    );
    let taken = make(&device, &own, "Book").unwrap_err().to_string();
    assert!(taken.contains("already there"), "{taken}");
    let long = "x".repeat(201);
    let bad = [
        "",
        "  ",
        ".hid",
        "..",
        "a/b",
        "a\\b",
        "a:b",
        "a*",
        "a?",
        "a\"",
        "a<",
        "a>",
        "a|",
        "a\u{7}",
        "dot.",
        long.as_str(),
    ];
    for name in bad {
        assert!(make(&device, &own, name).is_err(), "{name:?}");
    }
    assert!(
        make(&device, &format!("{own}/nowhere"), "in").is_err(),
        "no parents"
    );
    assert!(!phone.own().join("nowhere").exists());
    let android = phone.folder("Android");
    assert!(make(&device, &android, "Data").is_err(), "closed to apps");
    assert!(!phone.own().join("Android/Data").exists());
    make(&device, &text(device.dir.path()), "in").unwrap_err();
}
