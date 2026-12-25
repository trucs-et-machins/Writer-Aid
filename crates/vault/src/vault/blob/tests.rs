use std::fs;
use std::path::{Path, PathBuf};

use secrecy::SecretString;
use wa_domain::{Id, PageId};

use super::{Vault, empty_blob, write_new_object};
use crate::envelope::{ObjectKind, size};
use crate::error::VaultError;
use crate::fsx;
use crate::header::Profile;
use crate::kdf::KdfParams;
use crate::layout::object_path;

const FAST: KdfParams = KdfParams::fast_insecure();
const MIB: usize = 1 << 20;

fn vault(dir: &Path) -> Vault {
    let pass = SecretString::from("synthetic passphrase: seven ravens over the mill");
    Vault::create(dir, &pass, Profile::Synthetic, FAST)
        .unwrap()
        .0
}

fn id(byte: u8) -> Id<()> {
    Id::from_bytes([byte; 16])
}

fn path_of(dir: &Path, kind: ObjectKind, of: &Id<()>) -> PathBuf {
    object_path(dir, kind, of.as_bytes()).unwrap()
}

fn copy_file(from: &Path, to: &Path) {
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::copy(from, to).unwrap();
}

#[test]
fn write_new_stores_once_and_never_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let blob = id(1);
    write_new_object(&vault, ObjectKind::Blob, &blob, b"first").unwrap();
    let again = write_new_object(&vault, ObjectKind::Blob, &blob, b"second");
    assert!(
        matches!(again, Err(VaultError::AlreadyExists)),
        "second write refused"
    );
    let kept = vault.read(ObjectKind::Blob, &blob).unwrap().unwrap();
    assert_eq!(kept.as_slice(), b"first", "the first bytes stay");
}

#[test]
fn replacing_write_is_refused_for_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let blob = id(2);
    write_new_object(&vault, ObjectKind::Blob, &blob, b"first").unwrap();
    let replaced = vault.write(ObjectKind::Blob, &blob, b"second");
    assert!(
        matches!(replaced, Err(VaultError::WriteOnce)),
        "plain write refused"
    );
    let kept = vault.read(ObjectKind::Blob, &blob).unwrap().unwrap();
    assert_eq!(kept.as_slice(), b"first", "nothing replaced");
}

#[test]
fn blob_is_synced_and_is_listed_in_its_own_folder() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    assert!(ObjectKind::SYNCED.contains(&ObjectKind::Blob));
    assert!(ObjectKind::SYNCED.contains(&ObjectKind::Attachment));
    write_new_object(&vault, ObjectKind::Blob, &id(3), b"x").unwrap();
    assert_eq!(vault.list(ObjectKind::Blob).unwrap(), vec![[3; 16]]);
}

#[test]
fn blob_cannot_open_as_another_kind_or_id() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let (blob, other) = (id(4), id(5));
    write_new_object(&vault, ObjectKind::Blob, &blob, b"pixels").unwrap();
    let bytes = path_of(dir.path(), ObjectKind::Blob, &blob);
    copy_file(&bytes, &path_of(dir.path(), ObjectKind::Blob, &other));
    copy_file(&bytes, &path_of(dir.path(), ObjectKind::Page, &blob));
    copy_file(&bytes, &path_of(dir.path(), ObjectKind::Attachment, &blob));
    let as_other_id = vault.read(ObjectKind::Blob, &other);
    assert!(
        matches!(as_other_id, Err(VaultError::Damaged)),
        "renamed to another id"
    );
    let as_page = vault.read(ObjectKind::Page, &blob);
    assert!(
        matches!(as_page, Err(VaultError::Damaged)),
        "read as a page"
    );
    let as_meta = vault.read(ObjectKind::Attachment, &blob);
    assert!(
        matches!(as_meta, Err(VaultError::Damaged)),
        "read as metadata"
    );
}

#[test]
fn page_cannot_open_as_a_blob() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let page = PageId::from_bytes([6; 16]);
    vault.write(ObjectKind::Page, &page, b"text").unwrap();
    let raw = Id::<()>::from_bytes([6; 16]);
    copy_file(
        &path_of(dir.path(), ObjectKind::Page, &raw),
        &path_of(dir.path(), ObjectKind::Blob, &raw),
    );
    let read = vault.read(ObjectKind::Blob, &raw);
    assert!(
        matches!(read, Err(VaultError::Damaged)),
        "a page is not a blob"
    );
}

#[test]
fn blob_cap_holds_at_the_limit_and_one_byte_over_on_write() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let full = vec![7_u8; size::content_max(ObjectKind::Blob)];
    assert_eq!(full.len(), 16 * MIB);
    write_new_object(&vault, ObjectKind::Blob, &id(7), &full).unwrap();
    let stored = vault.read(ObjectKind::Blob, &id(7)).unwrap().unwrap();
    assert_eq!(stored.len(), full.len(), "exact limit round trips");
    let size = fs::metadata(path_of(dir.path(), ObjectKind::Blob, &id(7)))
        .unwrap()
        .len();
    assert_eq!(
        usize::try_from(size).unwrap(),
        size::envelope_max(ObjectKind::Blob)
    );
    let over = vec![7_u8; full.len() + 1];
    let refused = write_new_object(&vault, ObjectKind::Blob, &id(8), &over);
    assert!(
        matches!(refused, Err(VaultError::TooLarge)),
        "one byte over refused"
    );
    assert!(
        !path_of(dir.path(), ObjectKind::Blob, &id(8)).exists(),
        "nothing written"
    );
}

#[test]
fn blob_file_one_byte_over_the_limit_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let blob = id(9);
    let path = path_of(dir.path(), ObjectKind::Blob, &blob);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fsx::write_atomic(&path, &vec![0_u8; size::envelope_max(ObjectKind::Blob) + 1]).unwrap();
    let read = vault.read(ObjectKind::Blob, &blob);
    assert!(
        matches!(read, Err(VaultError::Damaged)),
        "oversize file refused"
    );
}

#[test]
fn pin_file_one_byte_over_the_limit_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let pin = id(12);
    let path = path_of(dir.path(), ObjectKind::Pin, &pin);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let cap = size::envelope_max(ObjectKind::Attachment);
    fsx::write_atomic(&path, &vec![0_u8; cap + 1]).unwrap();
    let read = vault.read(ObjectKind::Pin, &pin);
    assert!(
        matches!(read, Err(VaultError::Damaged)),
        "oversize pin file refused"
    );
}

#[test]
fn attachment_metadata_cap_holds_at_the_limit_and_one_byte_over() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let full = vec![1_u8; size::content_max(ObjectKind::Attachment)];
    vault.write(ObjectKind::Attachment, &id(10), &full).unwrap();
    let over = vec![1_u8; full.len() + 1];
    let refused = vault.write(ObjectKind::Attachment, &id(11), &over);
    assert!(
        matches!(refused, Err(VaultError::TooLarge)),
        "64 KiB + 1 refused"
    );
}

#[test]
fn an_emptied_blob_still_opens_as_empty_and_an_absent_one_stays_absent() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    write_new_object(&vault, ObjectKind::Blob, &id(12), b"picture bytes").unwrap();
    empty_blob(&vault, &id(12)).unwrap();
    let opened = vault.read(ObjectKind::Blob, &id(12)).unwrap();
    assert!(opened.as_deref().is_some_and(Vec::is_empty), "opens, empty");
    empty_blob(&vault, &id(13)).unwrap();
    assert!(!path_of(dir.path(), ObjectKind::Blob, &id(13)).exists());
}
