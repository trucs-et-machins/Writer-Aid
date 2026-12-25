//! A purged picture across a re-key, on synthetic vaults: the marker crosses without its blob,
//! and wins over a live record in the new folder.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::Id;
use wa_vault::{
    KdfParams, ObjectKind, Profile, Vault, empty_blob, read_stored, seal_object, write_new_object,
};

use super::super::{Carried, IMAGE_KINDS, carry};

const MARKER: &[u8] = br#"{"state":"gone","id":"0e1r70w3ge1r70w3ge1r70w3ge","deleted":9}"#;
const LIVE: &[u8] = br#"{"state":"live","name":"x"}"#;

fn vault_in(dir: &Path, words: &str) -> Vault {
    let pass = SecretString::from(format!("synthetic passphrase: {words}"));
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn picture() -> Id<()> {
    Id::from_bytes([7; 16])
}

/// A record of `vault`, and its blob when given.
fn write(vault: &Vault, record: &[u8], blob: Option<&[u8]>) {
    write_new_object(vault, ObjectKind::Attachment, &picture(), record).unwrap();
    if let Some(blob) = blob {
        write_new_object(vault, ObjectKind::Blob, &picture(), blob).unwrap();
    }
}

fn run(old: &Vault, new: &Vault) -> Carried {
    let kept = (old.dir().join("kept"), new.dir().join("kept"));
    carry(old, new, (&kept.0, &kept.1), &IMAGE_KINDS)
}

fn held(vault: &Vault, kind: ObjectKind) -> Option<Vec<u8>> {
    let plain = read_stored(vault, kind, &picture()).unwrap();
    plain.map(|bytes| bytes.to_vec())
}

#[test]
fn a_purged_picture_crosses_as_its_marker_with_or_without_a_blob() {
    for emptied in [true, false] {
        let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = vault_in(a.path(), "old");
        write(&old, MARKER, emptied.then_some(&b"bytes"[..]));
        if emptied {
            empty_blob(&old, &picture()).unwrap();
        }
        let new = vault_in(b.path(), "new");
        let carried = run(&old, &new);
        assert_eq!((carried.written, carried.pending()), (1, 0), "{carried:?}");
        assert_eq!(held(&new, ObjectKind::Attachment), Some(MARKER.to_vec()));
        assert_eq!(held(&new, ObjectKind::Blob), None);
        assert_eq!(run(&old, &new).pending(), 0);
    }
}

#[test]
fn a_removal_wins_over_the_live_copy_of_the_new_folder_and_empties_its_blob() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = vault_in(a.path(), "old");
    write(&old, MARKER, None);
    let new = vault_in(b.path(), "new");
    write(&new, LIVE, Some(b"bytes"));
    let carried = run(&old, &new);
    assert_eq!((carried.written, carried.pending()), (1, 0), "{carried:?}");
    assert_eq!(held(&new, ObjectKind::Attachment), Some(MARKER.to_vec()));
    assert_eq!(held(&new, ObjectKind::Blob), Some(Vec::new()));
}

#[test]
fn an_older_live_copy_carried_after_a_removal_is_emptied() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let older = vault_in(a.path(), "older");
    write(&older, LIVE, Some(b"bytes"));
    let new = vault_in(b.path(), "new");
    write(&new, MARKER, None);
    assert_eq!(run(&older, &new).pending(), 0);
    assert_eq!(held(&new, ObjectKind::Attachment), Some(MARKER.to_vec()));
    assert_eq!(held(&new, ObjectKind::Blob), Some(Vec::new()));
}

#[test]
fn a_marker_set_aside_by_a_lost_race_wins_over_a_live_record() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let old = vault_in(a.path(), "old");
    let id = picture();
    let sealed = seal_object(&old, ObjectKind::Attachment, &id, MARKER).unwrap();
    let kept = a.path().join("kept");
    let name = kept.join(format!("attachments-{id}-lost.wa"));
    std::fs::create_dir_all(&kept).unwrap();
    wa_vault::fsx::write_atomic(&name, &sealed).unwrap();
    let new = vault_in(b.path(), "new");
    write(&new, LIVE, Some(b"bytes"));
    assert_eq!(run(&old, &new).pending(), 0);
    assert_eq!(held(&new, ObjectKind::Attachment), Some(MARKER.to_vec()));
    assert_eq!(held(&new, ObjectKind::Blob), Some(Vec::new()));
}
