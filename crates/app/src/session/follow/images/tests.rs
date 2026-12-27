//! The image carry on synthetic vaults: two generations with different keys. The real path
//! (unlock and the stale import) is in `tests/rekey/images.rs`.

use std::fs;
use std::path::Path;

use secrecy::SecretString;
use wa_domain::Id;
use wa_vault::{KdfParams, ObjectKind, Profile, Vault, read_stored, write_new_object};

use super::{Carried, IMAGE_KINDS, carry, stash};

fn vault_in(dir: &Path, words: &str) -> Vault {
    let pass = SecretString::from(format!("synthetic passphrase: {words}"));
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn old_with_image(dir: &Path) -> (Vault, Id<()>) {
    let old = vault_in(dir, "old");
    let id = Id::<()>::from_bytes([7; 16]);
    write_new_object(
        &old,
        ObjectKind::Attachment,
        &id,
        br#"{"state":"live","name":"x"}"#,
    )
    .unwrap();
    write_new_object(&old, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    (old, id)
}

#[test]
fn a_malformed_gone_marker_keeps_its_blob_behind() {
    let (old_dir, new_dir) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = vault_in(old_dir.path(), "old");
    let new = vault_in(new_dir.path(), "new");
    let id = Id::<()>::from_bytes([5; 16]);
    write_new_object(
        &old,
        ObjectKind::Attachment,
        &id,
        br#"{"state":"gone","deleted":"x"}"#,
    )
    .unwrap();
    write_new_object(&old, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    run(&old, &new, &IMAGE_KINDS);
    assert!(
        read_stored(&new, ObjectKind::Blob, &id).unwrap().is_none(),
        "blob not carried"
    );
    assert!(
        read_stored(&new, ObjectKind::Attachment, &id)
            .unwrap()
            .is_some(),
        "the marker crosses without its blob, as a well-formed one does"
    );
}

fn run(old: &Vault, new: &Vault, kinds: &[ObjectKind]) -> Carried {
    carry(
        old,
        new,
        (&old.dir().join("kept"), &new.dir().join("kept")),
        kinds,
    )
}

#[test]
fn an_image_the_new_folder_lacks_is_written_into_it_and_the_old_copy_stays() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    let carried = run(&old, &new, &IMAGE_KINDS);
    assert_eq!(
        (carried.written, carried.present, carried.pending()),
        (2, 0, 0)
    );
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
    assert!(read_stored(&old, ObjectKind::Blob, &id).unwrap().is_some());
}

#[test]
fn a_crash_between_blob_and_metadata_is_finished_by_the_next_carry() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    assert_eq!(run(&old, &new, &[ObjectKind::Blob]).written, 1);
    assert!(
        read_stored(&new, ObjectKind::Attachment, &id)
            .unwrap()
            .is_none()
    );
    let again = run(&old, &new, &IMAGE_KINDS);
    assert_eq!((again.written, again.present), (1, 1));
    assert!(
        read_stored(&new, ObjectKind::Attachment, &id)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_good_copy_in_the_new_folder_is_never_replaced() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    write_new_object(&new, ObjectKind::Blob, &id, b"already here").unwrap();
    let carried = run(&old, &new, &IMAGE_KINDS);
    assert_eq!(
        (carried.written, carried.present, carried.repaired),
        (1, 1, 0)
    );
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"already here");
}

#[test]
fn a_damaged_new_copy_is_set_aside_under_kept_and_the_good_one_written() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    let folder = b.path().join("blobs");
    fs::create_dir_all(&folder).unwrap();
    wa_vault::fsx::write_atomic(&folder.join(format!("{id}.wa")), b"damaged copy").unwrap();
    let carried = run(&old, &new, &IMAGE_KINDS);
    assert_eq!(
        (carried.repaired, carried.written, carried.pending()),
        (1, 2, 0)
    );
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
    let set_aside = b.path().join("kept").join(format!("blobs-{id}-damaged.wa"));
    assert_eq!(fs::read(set_aside).unwrap(), b"damaged copy");
}

#[test]
fn a_corrupted_old_blob_stays_where_it_is_and_is_counted() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let bad = a.path().join("blobs").join(format!("{id}.wa"));
    wa_vault::fsx::write_atomic(&bad, b"not an envelope at all").unwrap();
    let new = vault_in(b.path(), "new");
    let carried = run(&old, &new, &IMAGE_KINDS);
    assert_eq!((carried.written, carried.unreadable), (0, 1));
    assert!(read_stored(&new, ObjectKind::Blob, &id).unwrap().is_none());
    assert!(
        read_stored(&new, ObjectKind::Attachment, &id)
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(&bad).unwrap(), b"not an envelope at all");
}

#[test]
fn an_old_blob_longer_than_its_kind_allows_is_refused_before_it_is_read() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let big = a.path().join("blobs").join(format!("{id}.wa"));
    wa_vault::fsx::write_atomic(&big, &vec![0_u8; 20 << 20]).unwrap();
    let new = vault_in(b.path(), "new");
    assert_eq!(run(&old, &new, &[ObjectKind::Blob]).unreadable, 1);
}

#[test]
fn an_image_set_aside_by_a_lost_race_is_carried_from_kept() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (ours, id) = old_with_image(a.path());
    let older = vault_in(b.path(), "older");
    let left = stash(&ours, &older, &b.path().join("kept"), |_name| false).unwrap();
    assert!(left.is_empty());
    let winner_dir = tempfile::tempdir().unwrap();
    let winner = vault_in(winner_dir.path(), "winner");
    let carried = carry(
        &older,
        &winner,
        (&b.path().join("kept"), &winner_dir.path().join("kept")),
        &IMAGE_KINDS,
    );
    assert_eq!(carried.written, 2, "{carried:?}");
    let blob = read_stored(&winner, ObjectKind::Blob, &id)
        .unwrap()
        .unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
}

#[test]
fn an_image_damaged_twice_is_set_aside_twice_and_written_again() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (old, id) = old_with_image(a.path());
    let new = vault_in(b.path(), "new");
    let folder = b.path().join("blobs");
    fs::create_dir_all(&folder).unwrap();
    let damaged = folder.join(format!("{id}.wa"));
    for copy in [&b"first damage"[..], b"second damage"] {
        wa_vault::fsx::write_atomic(&damaged, copy).unwrap();
        let carried = run(&old, &new, &IMAGE_KINDS);
        assert_eq!((carried.repaired, carried.pending()), (1, 0));
    }
    let kept = b.path().join("kept");
    let first = kept.join(format!("blobs-{id}-damaged.wa"));
    let second = kept.join(format!("blobs-{id}-damaged-1.wa"));
    assert_eq!(fs::read(first).unwrap(), b"first damage");
    assert_eq!(fs::read(second).unwrap(), b"second damage");
    let blob = read_stored(&new, ObjectKind::Blob, &id).unwrap().unwrap();
    assert_eq!(blob.as_slice(), b"picture bytes");
}
