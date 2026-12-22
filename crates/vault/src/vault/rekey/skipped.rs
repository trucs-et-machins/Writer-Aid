//! Images a re-key cannot copy: a damaged or vanished one is skipped and named by its id; an
//! I/O error stops the re-key, as a page does.

use std::path::{Path, PathBuf};

use wa_domain::Id;

use super::super::Vault;
use super::super::blob::write_new_object;
use super::rekey_report;
use super::tests::{FAST, NEW, pass, read, written};
use crate::envelope::ObjectKind;

/// The raw id of the image the tests write.
const IMAGE: [u8; 16] = [9; 16];

/// `dir/v2` with two pages and one image, metadata and blob.
fn with_image(dir: &Path) -> Vault {
    let old = written(dir);
    let id = Id::<()>::from_bytes(IMAGE);
    old.write(ObjectKind::Attachment, &id, b"{\"state\":\"live\"}")
        .unwrap();
    write_new_object(&old, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    old
}

fn blob_file(vault: &Vault) -> PathBuf {
    vault
        .dir()
        .join("blobs")
        .join(format!("{}.wa", Id::<()>::from_bytes(IMAGE)))
}

#[test]
fn a_damaged_image_is_skipped_and_named_by_its_id() {
    let dir = tempfile::tempdir().unwrap();
    let old = with_image(dir.path());
    crate::fsx::write_atomic(&blob_file(&old), b"damaged").unwrap();
    let done = rekey_report(&old, &dir.path().join("v3"), &pass(NEW), FAST).unwrap();
    assert_eq!(done.skipped, vec![IMAGE]);
    assert_eq!(
        read(&done.vault, ObjectKind::Page, 1),
        b"Synthetic chapter one."
    );
    let id = Id::<()>::from_bytes(IMAGE);
    assert!(done.vault.read(ObjectKind::Blob, &id).unwrap().is_none());
}

#[test]
fn an_image_with_no_damage_is_copied_and_not_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let old = with_image(dir.path());
    let done = rekey_report(&old, &dir.path().join("v3"), &pass(NEW), FAST).unwrap();
    assert_eq!(done.skipped, Vec::<[u8; 16]>::new());
    let id = Id::<()>::from_bytes(IMAGE);
    let blob = done.vault.read(ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
}

#[cfg(unix)]
mod unix {
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::super::rekey_report;
    use super::super::tests::{NEW, pass};
    use super::{FAST, IMAGE, blob_file, with_image};

    #[test]
    fn an_image_that_vanished_after_listing_is_skipped_like_a_damaged_one() {
        let dir = tempfile::tempdir().unwrap();
        let old = with_image(dir.path());
        let blob = blob_file(&old);
        fs::remove_file(&blob).unwrap();
        symlink(dir.path().join("nowhere"), &blob).unwrap();
        let done = rekey_report(&old, &dir.path().join("v3"), &pass(NEW), FAST).unwrap();
        assert_eq!(done.skipped, vec![IMAGE]);
    }

    #[test]
    fn an_unreadable_image_stops_the_rekey_instead_of_being_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let old = with_image(dir.path());
        fs::set_permissions(blob_file(&old), fs::Permissions::from_mode(0o000)).unwrap();
        let root = dir.path().join("v3");
        rekey_report(&old, &root, &pass(NEW), FAST).unwrap_err();
        assert!(!root.join("vault.json").exists(), "no vault was written");
    }
}
