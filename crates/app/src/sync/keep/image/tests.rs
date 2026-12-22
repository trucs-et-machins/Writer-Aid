use secrecy::SecretString;
use wa_domain::Id;
use wa_sync::Content;
use wa_vault::{KdfParams, ObjectKind, Profile, Vault, seal_object};

use super::{check, content, same_blob, same_contents, set_aside};
use crate::load::Object;

const ID: [u8; 16] = [7; 16];

fn vault(dir: &std::path::Path) -> Vault {
    let pass = SecretString::from("synthetic passphrase for the image checks");
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .unwrap()
        .0
}

fn object(kind: ObjectKind) -> Object {
    Object { kind, id: ID }
}

fn sealed(vault: &Vault, kind: ObjectKind, data: &[u8]) -> Vec<u8> {
    seal_object(vault, kind, &Id::<()>::from_bytes(ID), data).unwrap()
}

#[test]
fn a_cut_off_blob_is_refused_and_the_whole_one_passes() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let whole = sealed(&vault, ObjectKind::Blob, b"picture bytes");
    let path = format!("blobs/{}.wa", Id::<()>::from_bytes(ID));
    check(&vault, object(ObjectKind::Blob), &path, &whole).unwrap();
    let cut = &whole[..whole.len() - 9];
    assert!(
        check(&vault, object(ObjectKind::Blob), &path, cut).is_err(),
        "cut off"
    );
    let head = &whole[..whole.len() / 2];
    assert!(
        check(&vault, object(ObjectKind::Blob), &path, head).is_err(),
        "half"
    );
}

#[test]
fn two_copies_of_one_blob_with_other_nonces_are_the_same_image() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let ours = sealed(&vault, ObjectKind::Blob, b"picture bytes");
    let theirs = sealed(&vault, ObjectKind::Blob, b"picture bytes");
    assert_ne!(ours, theirs, "other nonce, other bytes");
    let blob = object(ObjectKind::Blob);
    assert_eq!(same_blob(&vault, blob, &ours, &theirs), Some(true));
    let broken = &theirs[..theirs.len() - 1];
    assert_eq!(
        same_blob(&vault, blob, &ours, broken),
        None,
        "not both open"
    );
}

#[test]
fn two_blobs_of_one_id_with_other_contents_are_a_clash() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let ours = sealed(&vault, ObjectKind::Blob, b"picture bytes");
    let other = sealed(&vault, ObjectKind::Blob, b"other bytes");
    let blob = object(ObjectKind::Blob);
    assert_eq!(same_blob(&vault, blob, &ours, &other), Some(false));
}

#[test]
fn attachment_records_with_equal_contents_are_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let ours = sealed(&vault, ObjectKind::Attachment, br#"{"state":"live"}"#);
    let theirs = sealed(&vault, ObjectKind::Attachment, br#"{"state":"live"}"#);
    let other = sealed(&vault, ObjectKind::Attachment, br#"{"state":"gone"}"#);
    let kind = object(ObjectKind::Attachment);
    assert!(same_contents(&vault, kind, &ours, &theirs));
    assert!(!same_contents(&vault, kind, &ours, &other));
}

#[test]
fn a_gone_attachment_marker_is_a_removal_that_travels() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let kind = object(ObjectKind::Attachment);
    let gone = sealed(
        &vault,
        ObjectKind::Attachment,
        br#"{"state":"gone","id":"x"}"#,
    );
    let live = sealed(
        &vault,
        ObjectKind::Attachment,
        br#"{"state":"live","id":"x"}"#,
    );
    let malformed = sealed(
        &vault,
        ObjectKind::Attachment,
        br#"{"state":"gone","deleted":"x"}"#,
    );
    assert_eq!(content(&vault, kind, &malformed), Content::Gone);
    let odd = sealed(&vault, ObjectKind::Attachment, br#"{"state":"later"}"#);
    assert_eq!(content(&vault, kind, &gone), Content::Gone);
    assert_eq!(content(&vault, kind, &live), Content::Live);
    assert_eq!(content(&vault, kind, &odd), Content::Sealed);
    assert_eq!(content(&vault, kind, b"junk"), Content::Unreadable);
}

#[test]
fn a_blob_is_live_when_it_opens_and_unreadable_when_damaged() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault(dir.path());
    let good = sealed(&vault, ObjectKind::Blob, b"picture bytes");
    let blob = object(ObjectKind::Blob);
    assert_eq!(content(&vault, blob, &good), Content::Live);
    assert_eq!(content(&vault, blob, b"damaged"), Content::Unreadable);
}

#[test]
fn a_damaged_blob_set_aside_again_with_the_same_bytes_is_kept_once() {
    let dir = tempfile::tempdir().unwrap();
    let paths = crate::paths::Paths::new(dir.path().join("vault"));
    let blob = object(ObjectKind::Blob);
    set_aside(&paths, blob, b"damaged").unwrap();
    set_aside(&paths, blob, b"damaged").unwrap();
    assert_eq!(
        std::fs::read_dir(paths.kept()).unwrap().count(),
        1,
        "kept once"
    );
    set_aside(&paths, blob, b"other damage").unwrap();
    assert_eq!(
        std::fs::read_dir(paths.kept()).unwrap().count(),
        2,
        "other bytes are kept"
    );
}
