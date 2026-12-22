//! The picture records an open vault holds (ADR 0027): read at unlock, brought up to date when
//! sync installs a file, gone at lock. Real sessions on synthetic vaults; no blob is opened.

use std::fs;

use wa_api::LockVault;
use wa_domain::{Attachment, AttachmentRecord, Extra, Id, PictureState, Timestamp};
use wa_vault::{ObjectKind, Vault, fsx};

use super::Device;
use super::join::unlock;
use crate::attachments::records::picture_of;
use crate::load::Object;
use crate::tests::PASSPHRASE;

const SHA: &str = "ab00000000000000000000000000000000000000000000000000000000000001";

/// A live picture record of `id`, as its file holds it.
pub(super) fn live(id: [u8; 16]) -> Vec<u8> {
    let picture = Attachment {
        id: Some(Id::from_bytes(id)),
        name: Some(format!("Map {}", id[0])),
        mime: "image/png".to_owned(),
        width: 1,
        height: 1,
        bytes: 1,
        sha256: SHA.to_owned(),
        created: Timestamp::from_millis(0),
        extra: Extra::new(),
    };
    AttachmentRecord::Live(Box::new(picture)).write().unwrap()
}

/// The gone marker of `id`, as its file holds it.
pub(super) fn gone(id: [u8; 16]) -> Vec<u8> {
    let marker = wa_domain::AttachmentTombstone {
        id: Some(Id::from_bytes(id)),
        deleted: Timestamp::from_millis(9),
        extra: Extra::new(),
    };
    AttachmentRecord::Gone(Box::new(marker)).write().unwrap()
}

/// Writes the attachment file of `id` in the open vault, the way a download leaves it.
pub(super) fn file(device: &Device, id: [u8; 16], bytes: &[u8]) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    open.vault()
        .write(ObjectKind::Attachment, &Id::<()>::from_bytes(id), bytes)
        .unwrap();
}

/// Writes a blob file of junk, not sealed, for picture `id`.
pub(super) fn junk_blob(vault: &Vault, id: [u8; 16]) {
    let folder = vault.dir().join("blobs");
    fs::create_dir_all(&folder).unwrap();
    let name = format!("{}.wa", Id::<()>::from_bytes(id));
    fsx::write_atomic(&folder.join(name), b"junk").unwrap();
}

/// Tells the open session that sync installed the file of `id`, as the sync does.
pub(super) fn installed(device: &Device, id: [u8; 16]) -> bool {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    open.fold(Object {
        kind: ObjectKind::Attachment,
        id,
    })
}

/// How many records the open session holds, and how many files did not read.
fn held(device: &Device) -> (usize, usize) {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    (open.images.len(), open.images.unreadable_count())
}

/// Where picture `n` stands in the open session.
fn state(device: &Device, n: u8) -> PictureState {
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    let shared = open.workspace.store().shared();
    picture_of(&shared, &open.images, &[n; 16])
}

pub(super) fn relock_and_unlock(device: &Device) {
    device.ask(&LockVault).unwrap();
    unlock(device, PASSPHRASE).unwrap();
}

#[test]
fn the_records_are_held_after_an_unlock() {
    let (device, _words) = Device::created();
    file(&device, [1; 16], &live([1; 16]));
    file(&device, [2; 16], &live([2; 16]));
    relock_and_unlock(&device);
    assert_eq!(held(&device), (2, 0));
    assert_eq!(state(&device, 1), PictureState::NotYet, "no blob yet");
}

#[test]
fn a_record_that_sync_installs_is_held_without_a_new_unlock() {
    let (device, _words) = Device::created();
    relock_and_unlock(&device);
    assert_eq!(held(&device), (0, 0));
    file(&device, [3; 16], &live([3; 16]));
    assert!(installed(&device, [3; 16]));
    assert_eq!(held(&device), (1, 0));
}

#[test]
fn a_gone_marker_that_arrives_updates_the_held_record() {
    let (device, _words) = Device::created();
    file(&device, [4; 16], &live([4; 16]));
    relock_and_unlock(&device);
    assert_eq!(state(&device, 4), PictureState::NotYet);
    file(&device, [4; 16], &gone([4; 16]));
    assert!(installed(&device, [4; 16]));
    assert_eq!(state(&device, 4), PictureState::Removed);
}

#[test]
fn after_a_lock_nothing_of_the_records_is_left() {
    let (device, _words) = Device::created();
    file(&device, [5; 16], &live([5; 16]));
    relock_and_unlock(&device);
    device.ask(&LockVault).unwrap();
    let mut inner = device.manager.lock();
    assert!(
        inner.session.unlocked_mut().is_none(),
        "the vault is closed"
    );
}

#[test]
fn a_damaged_record_neither_stops_the_unlock_nor_hides_the_others() {
    let (device, _words) = Device::created();
    file(&device, [6; 16], &live([6; 16]));
    file(&device, [7; 16], b"not a record at all");
    file(&device, [8; 16], &live([8; 16]));
    relock_and_unlock(&device);
    assert_eq!(held(&device), (2, 1));
    assert_eq!(state(&device, 8), PictureState::NotYet);
}

#[test]
fn a_picture_folder_that_cannot_be_listed_stops_nothing_and_counts_as_not_read() {
    let (device, _words) = Device::created();
    file(&device, [11; 16], &live([11; 16]));
    device.ask(&LockVault).unwrap();
    let folder = device.manager.paths.vault().join("attachments");
    fs::remove_dir_all(&folder).unwrap();
    fsx::write_atomic(&folder, b"a file where the folder should be").unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    let mut inner = device.manager.lock();
    let open = inner.session.unlocked_mut().unwrap();
    assert!(!open.images.listed(), "marked as not listed");
    assert_eq!(open.images.len(), 0, "nothing held");
    let shared = open.workspace.store().shared();
    assert_eq!(
        picture_of(&shared, &open.images, &[11; 16]),
        PictureState::NotYet
    );
}

#[test]
fn unlock_with_a_thousand_records_reads_no_blob() {
    let (device, _words) = Device::created();
    for n in 0..1000_u16 {
        let mut bytes = [0_u8; 16];
        bytes[14..].copy_from_slice(&n.to_be_bytes());
        file(&device, bytes, &live(bytes));
        let mut inner = device.manager.lock();
        junk_blob(inner.session.unlocked_mut().unwrap().vault(), bytes);
    }
    relock_and_unlock(&device);
    assert_eq!(held(&device), (1000, 0));
}
