//! The image carry on synthetic vaults: two generations with different keys, the new one
//! built without images, as an app that does not know them would leave it.

use std::fs;

use secrecy::SecretString;
use wa_domain::Id;
use wa_vault::{
    KdfParams, ObjectKind, Profile, Vault, VaultError, has_stored, read_stored, write_new_object,
};

use super::{IMAGE_KINDS, carry};

fn vault_in(dir: &std::path::Path, words: &str) -> Vault {
    let pass = SecretString::from(format!("synthetic passphrase: {words}"));
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn picture(id: &Id<()>, kind: ObjectKind, vault: &Vault, body: &[u8]) {
    write_new_object(vault, kind, id, body).expect("write");
}

fn old_with_image(dir: &std::path::Path) -> (Vault, Id<()>) {
    let old = vault_in(dir, "old");
    let id = Id::<()>::from_bytes([7; 16]);
    picture(
        &id,
        ObjectKind::Attachment,
        &old,
        br#"{"state":"live","name":"x"}"#,
    );
    picture(&id, ObjectKind::Blob, &old, b"picture bytes");
    (old, id)
}

#[test]
fn an_image_the_new_generation_lacks_is_carried_into_its_folder() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    let carried = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!(
        (carried.written, carried.present, carried.unreadable),
        (2, 0, 0)
    );
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
    assert!(
        has_stored(&old, ObjectKind::Blob, id.as_bytes()).unwrap(),
        "old copy stays"
    );
}

#[test]
fn a_file_the_new_folder_has_is_never_replaced() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    picture(&id, ObjectKind::Blob, &new, b"already here");
    let carried = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!((carried.written, carried.present), (1, 1));
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"already here");
}

#[test]
fn a_carry_repeated_after_a_crash_adds_only_what_is_missing() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    carry(&old, &new, &IMAGE_KINDS).unwrap();
    let again = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!((again.written, again.present), (0, 2));
    let blob_path = b.path().join("blobs").join(format!("{id}.wa"));
    fs::remove_file(&blob_path).unwrap();
    let after_crash = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!((after_crash.written, after_crash.present), (1, 1));
    assert!(has_stored(&new, ObjectKind::Blob, id.as_bytes()).unwrap());
}

#[test]
fn a_corrupted_blob_stays_in_the_old_folder_and_is_counted() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let bad = a.path().join("blobs").join(format!("{id}.wa"));
    wa_vault::fsx::write_atomic(&bad, b"not an envelope at all").unwrap();
    let new = vault_in(b.path(), "new");
    let carried = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!((carried.written, carried.unreadable), (1, 1));
    assert!(!has_stored(&new, ObjectKind::Blob, id.as_bytes()).unwrap());
    assert_eq!(fs::read(&bad).unwrap(), b"not an envelope at all");
}

#[test]
fn a_file_longer_than_its_kind_allows_is_refused_before_it_is_read() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let big = a.path().join("blobs").join(format!("{id}.wa"));
    wa_vault::fsx::write_atomic(&big, &vec![0_u8; 20 << 20]).unwrap();
    let new = vault_in(b.path(), "new");
    let carried = carry(&old, &new, &IMAGE_KINDS).unwrap();
    assert_eq!(carried.unreadable, 1);
    let read = read_stored(&old, ObjectKind::Blob, &id);
    assert!(matches!(read, Err(VaultError::Damaged)));
}

#[test]
fn only_the_kinds_given_are_carried() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    let carried = carry(&old, &new, &[ObjectKind::Blob]).unwrap();
    assert_eq!(carried.written, 1);
    assert!(has_stored(&new, ObjectKind::Blob, id.as_bytes()).unwrap());
    assert!(!has_stored(&new, ObjectKind::Attachment, id.as_bytes()).unwrap());
}

#[test]
fn a_blob_copied_into_another_vault_does_not_open() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let other = vault_in(b.path(), "other");
    let folder = b.path().join("blobs");
    fs::create_dir_all(&folder).unwrap();
    fs::copy(
        a.path().join("blobs").join(format!("{id}.wa")),
        folder.join(format!("{id}.wa")),
    )
    .unwrap();
    assert!(matches!(
        read_stored(&other, ObjectKind::Blob, &id),
        Err(VaultError::Damaged)
    ));
    read_stored(&old, ObjectKind::Blob, &id).unwrap();
}
