//! The trash screen's calls in real sessions on synthetic vaults: a lock while the dialog
//! is open, and the picture of a map whose deletion was refused. Its helpers serve the
//! other `trash_*` tests.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use wa_api::{
    ApiError, Binder, GetImage, GetPage, ListTrash, LockVault, PurgePage, ReadTrash, RestoreTrash,
    Restored, TakeSnapshot, TrashEntry, TrashPage, TreeNode,
};
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use super::image_purge::{blob_len, image, map, readable, set, store};
use super::image_purge_sync::{pair, rounds};
use super::join::unlock;
use super::remote::Cloud;
use super::{Device, PASSPHRASE, files_under};

/// A chapter of the demo, and its scenes.
pub(super) const CHAPTER: &str = "ch1";
pub(super) const SCENES: [&str; 3] = ["s_arrival", "s_lamp", "s_supper"];

/// Where a page record on disk stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Live,
    Trashed,
    Gone,
}

/// What the trash screen shows.
pub(super) fn listed(device: &Device) -> Vec<TrashEntry> {
    device.ask(&ListTrash).unwrap()
}

/// The entry the trash screen shows for `id`.
pub(super) fn entry(device: &Device, id: PageId) -> TrashEntry {
    let found = listed(device).into_iter().find(|entry| entry.id == id);
    found.expect("the page is an entry of the trash")
}

/// Moves a page to the trash.
pub(super) fn trash(device: &Device, id: PageId) {
    device.ask(&TrashPage { id }).unwrap();
}

/// Restores from the trash screen.
pub(super) fn restore(device: &Device, id: PageId) -> Restored {
    device.ask(&RestoreTrash { id }).unwrap()
}

/// Deletes for good what the dialog showed as `agreed`.
pub(super) fn purge(device: &Device, agreed: &TrashEntry) -> Result<(), ApiError> {
    let seen = Some(agreed.seen.clone());
    device.ask(&PurgePage {
        id: agreed.id,
        seen,
    })
}

/// Takes a snapshot of a page.
pub(super) fn snapshot(device: &Device, id: PageId) {
    let label = "Synthetic label".to_owned();
    device.ask(&TakeSnapshot { id, label }).unwrap();
}

/// Every object of `kind` on disk, decrypted.
pub(super) fn records(device: &Device, kind: ObjectKind) -> Vec<(Id<()>, Value)> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(kind).unwrap().into_iter().map(Id::from_bytes);
    ids.map(|id| {
        let plain = vault.read(kind, &id).unwrap().unwrap();
        (id, serde_json::from_slice(&plain).unwrap())
    })
    .collect()
}

/// Where every page on disk stands.
pub(super) fn places(device: &Device) -> BTreeMap<PageId, Place> {
    let place = |record: &Value| match (&record["state"], &record["meta"]["trashed"]) {
        (state, _) if state == "gone" => Place::Gone,
        (_, Value::Null) => Place::Live,
        _ => Place::Trashed,
    };
    let found = records(device, ObjectKind::Page);
    found
        .iter()
        .map(|(id, record)| (Id::from_bytes(*id.as_bytes()), place(record)))
        .collect()
}

/// Every page of the binder: its id, its title and its text.
pub(super) fn binder(device: &Device) -> Vec<(PageId, String, String)> {
    fn walk(device: &Device, nodes: &[TreeNode], out: &mut Vec<(PageId, String, String)>) {
        for node in nodes {
            let id = node.page.id;
            let body = device.ask(&GetPage { id }).unwrap().page.body;
            out.push((id, node.page.title.clone(), body));
            walk(device, &node.children, out);
        }
    }
    let mut found = Vec::new();
    walk(device, &device.ask(&Binder).unwrap(), &mut found);
    found
}

/// Checks that each page on disk is live, deleted, or found from the trash screen, and that
/// the live ones of `watched` are in the binder.
pub(super) fn assert_in_reach(device: &Device, watched: &[PageId]) {
    let places = places(device);
    let trashed = places.iter().filter(|(_, at)| **at == Place::Trashed);
    let trashed: BTreeSet<PageId> = trashed.map(|(id, _)| *id).collect();
    let mut shown = BTreeSet::new();
    for entry in listed(device) {
        let read = ReadTrash {
            id: entry.id,
            snapshot: None,
        };
        let below = device.ask(&read).unwrap().below;
        shown.insert(entry.id);
        shown.extend(below.into_iter().map(|page| page.id));
    }
    assert_eq!(shown, trashed, "the screen shows exactly what is trashed");
    let binder: BTreeSet<PageId> = binder(device).into_iter().map(|page| page.0).collect();
    for id in watched.iter().filter(|id| places[*id] == Place::Live) {
        assert!(binder.contains(id), "a live page is in the binder");
    }
}

#[test]
fn a_lock_while_the_dialog_is_open_deletes_and_restores_nothing() {
    let (device, _words) = Device::created();
    let (chapter, kept) = (demo_page_id(CHAPTER), demo_page_id("s_tide"));
    trash(&device, chapter);
    trash(&device, kept);
    let agreed = entry(&device, chapter);
    let before = places(&device);
    device.ask(&LockVault).unwrap();
    let files = files_under(&device.vault_dir());
    assert_eq!(purge(&device, &agreed), Err(ApiError::Locked));
    let back = device.ask(&RestoreTrash { id: chapter });
    assert_eq!(back, Err(ApiError::Locked));
    assert_eq!(device.ask(&ListTrash), Err(ApiError::Locked));
    assert!(files == files_under(&device.vault_dir()), "nothing written");
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(places(&device), before, "nothing deleted or restored");
    purge(&device, &agreed).expect("nothing changed: the same agreement holds");
    let mut after = before;
    for page in SCENES.iter().chain(&[CHAPTER]) {
        after.insert(demo_page_id(page), Place::Gone);
    }
    assert_eq!(places(&device), after, "only what was agreed to");
}

#[test]
fn an_agreement_from_before_a_lock_is_refused_once_something_changed() {
    let (device, _words) = Device::created();
    let chapter = demo_page_id(CHAPTER);
    trash(&device, chapter);
    let agreed = entry(&device, chapter);
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    restore(&device, demo_page_id("s_lamp"));
    let before = places(&device);
    assert_eq!(purge(&device, &agreed), Err(ApiError::Conflict));
    assert_eq!(places(&device), before, "nothing deleted");
}

#[test]
fn a_refused_deletion_of_a_map_releases_no_picture() {
    let (device, _words) = Device::created();
    store(&device, 40);
    let page = map(&device, "Harbour");
    set(&device, page, 40);
    trash(&device, page);
    let agreed = entry(&device, page);
    let held = blob_len(&device, 40);
    snapshot(&device, page);
    assert_eq!(purge(&device, &agreed), Err(ApiError::Conflict));
    device.ask(&LockVault).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(readable(&device, 40), "also after an unlock, which retries");
    assert_eq!(blob_len(&device, 40), held, "the picture is whole");
    purge(&device, &entry(&device, page)).unwrap();
    let gone = device.ask(&GetImage { id: image(40) });
    assert_eq!(gone, Err(ApiError::PictureRemoved), "released with its map");
    assert_eq!(blob_len(&device, 40), Some(0));
}

#[test]
fn with_sync_a_refused_deletion_of_a_map_releases_no_picture_either() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    store(&laptop, 41);
    let page = map(&laptop, "Harbour");
    set(&laptop, page, 41);
    trash(&laptop, page);
    rounds(&laptop, &phone, 2);
    let agreed = entry(&laptop, page);
    restore(&phone, page);
    rounds(&phone, &laptop, 1);
    assert_eq!(purge(&laptop, &agreed), Err(ApiError::Conflict));
    rounds(&laptop, &phone, 3);
    for device in [&laptop, &phone] {
        assert!(readable(device, 41), "no round purges it");
    }
    trash(&laptop, page);
    purge(&laptop, &entry(&laptop, page)).unwrap();
    rounds(&laptop, &phone, 3);
    for device in [&laptop, &phone] {
        let gone = device.ask(&GetImage { id: image(41) });
        assert_eq!(gone, Err(ApiError::PictureRemoved), "released with its map");
    }
}
