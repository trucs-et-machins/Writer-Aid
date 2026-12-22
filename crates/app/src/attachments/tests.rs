//! Image metadata on synthetic vaults: the store rules, the read at unlock and the picture
//! state. No blob is opened by any of them.

use std::cell::RefCell;

use std::fs;

use secrecy::SecretString;
use wa_domain::{Attachment, AttachmentRecord, Id, PictureState, Timestamp};
use wa_vault::{KdfParams, ObjectKind, Profile, Vault, write_new_object};

use super::records::{Records, picture_of, read_records, read_with};
use super::store::{put_gone, put_live};

const SHA: &str = "ab00000000000000000000000000000000000000000000000000000000000001";

fn vault_in(dir: &std::path::Path) -> Vault {
    let pass = SecretString::from("synthetic passphrase: pictures".to_owned());
    Vault::create(dir, &pass, Profile::Synthetic, KdfParams::fast_insecure())
        .expect("synthetic vault")
        .0
}

fn picture(n: u8) -> Attachment {
    Attachment {
        id: Some(Id::from_bytes([n; 16])),
        name: Some(format!("Map {n}")),
        mime: "image/png".to_owned(),
        width: 640,
        height: 480,
        bytes: 1234,
        sha256: SHA.to_owned(),
        created: Timestamp::from_millis(5),
        extra: wa_domain::Extra::new(),
    }
}

fn object(n: u8) -> Id<()> {
    Id::from_bytes([n; 16])
}

fn on_disk(vault: &Vault, n: u8) -> Option<Vec<u8>> {
    let plain = wa_vault::read_stored(vault, ObjectKind::Attachment, &object(n)).ok()??;
    Some(plain.to_vec())
}

#[test]
fn a_live_record_is_stored_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_live(&vault, &mut records, &picture(1)).unwrap();
    let read = read_records(&vault);
    let Some(AttachmentRecord::Live(live)) = read.get(&[1; 16]) else {
        panic!("a live record");
    };
    assert_eq!(live.name.as_deref(), Some("Map 1"));
}

#[test]
fn a_live_record_is_written_once() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_live(&vault, &mut records, &picture(2)).unwrap();
    let first = on_disk(&vault, 2);
    let mut other = picture(2);
    other.name = Some("Changed".to_owned());
    assert!(put_live(&vault, &mut records, &other).is_err());
    assert_eq!(on_disk(&vault, 2), first, "the first record stays");
}

#[test]
fn a_live_record_never_replaces_a_gone_one() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_live(&vault, &mut records, &picture(3)).unwrap();
    put_gone(&vault, &mut records, object(3), Timestamp::from_millis(9)).unwrap();
    let marker = on_disk(&vault, 3);
    assert!(put_live(&vault, &mut records, &picture(3)).is_err());
    assert_eq!(on_disk(&vault, 3), marker, "gone wins");
    assert!(read_records(&vault).get(&[3; 16]).unwrap().is_gone());
}

#[test]
fn a_gone_marker_replaces_a_live_record_and_is_written_once_more_as_a_no_op() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_live(&vault, &mut records, &picture(4)).unwrap();
    put_gone(&vault, &mut records, object(4), Timestamp::from_millis(9)).unwrap();
    let marker = on_disk(&vault, 4);
    put_gone(&vault, &mut records, object(4), Timestamp::from_millis(99)).unwrap();
    assert_eq!(on_disk(&vault, 4), marker, "the first marker stays");
}

#[test]
fn a_marker_can_come_before_any_live_record() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_gone(&vault, &mut records, object(5), Timestamp::from_millis(9)).unwrap();
    assert!(read_records(&vault).get(&[5; 16]).unwrap().is_gone());
}

#[test]
fn a_record_of_an_unknown_state_or_unreadable_bytes_is_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    write_new_object(
        &vault,
        ObjectKind::Attachment,
        &object(6),
        br#"{"state":"archived"}"#,
    )
    .unwrap();
    let before = on_disk(&vault, 6);
    assert!(put_gone(&vault, &mut records, object(6), Timestamp::from_millis(9)).is_err());
    assert!(put_live(&vault, &mut records, &picture(6)).is_err());
    assert_eq!(on_disk(&vault, 6), before);
}

#[test]
fn a_limit_breaking_picture_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    let mut big = picture(7);
    big.bytes = wa_domain::STORED_MAX + 1;
    assert!(put_live(&vault, &mut records, &big).is_err());
    assert!(!vault.holds_file(ObjectKind::Attachment, &object(7)));
}

#[test]
fn a_corrupt_file_counts_as_unreadable_and_is_never_written_over() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let folder = vault.dir().join("attachments");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{}.wa", object(4)));
    wa_vault::fsx::write_atomic(&file, b"not an envelope at all").unwrap();
    let mut records = read_records(&vault);
    assert_eq!(records.unreadable_count(), 1);
    assert!(records.get(&[4; 16]).is_none(), "nothing held");
    assert!(
        put_live(&vault, &mut records, &picture(4)).is_err(),
        "not written over"
    );
    assert_eq!(fs::read(&file).unwrap(), b"not an envelope at all");
}

#[test]
fn unlock_reads_a_thousand_records_and_no_blob() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    for n in 0..1000_u16 {
        let mut bytes = [0_u8; 16];
        bytes[14..].copy_from_slice(&n.to_be_bytes());
        let id = Id::<()>::from_bytes(bytes);
        let mut it = picture(1);
        it.id = Some(id);
        put_live(&vault, &mut records, &it).unwrap();
        write_new_object(&vault, ObjectKind::Blob, &id, b"picture bytes").unwrap();
    }
    let ids = wa_vault::stored_ids(&vault, ObjectKind::Attachment).unwrap();
    let kinds = RefCell::new(Vec::new());
    let read = read_with(&ids, |kind, id| {
        kinds.borrow_mut().push(kind);
        wa_vault::read_stored(&vault, kind, &Id::<()>::from_bytes(*id))
    });
    assert_eq!(read.len(), 1000);
    assert_eq!(read.unreadable_count(), 0);
    let kinds = kinds.into_inner();
    assert_eq!(kinds.len(), 1000);
    assert!(kinds.iter().all(|kind| *kind == ObjectKind::Attachment));
}

#[test]
fn a_picture_is_here_from_its_file_and_is_never_opened_at_unlock() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let mut records = Records::default();
    put_live(&vault, &mut records, &picture(8)).unwrap();
    assert_eq!(picture_of(&vault, &records, &[8; 16]), PictureState::NotYet);
    let blobs = vault.dir().join("blobs");
    fs::create_dir_all(&blobs).unwrap();
    wa_vault::fsx::write_atomic(
        &blobs.join(format!("{}.wa", object(8))),
        b"junk, not sealed",
    )
    .unwrap();
    assert_eq!(picture_of(&vault, &records, &[8; 16]), PictureState::Here);
    put_gone(&vault, &mut records, object(8), Timestamp::from_millis(9)).unwrap();
    assert_eq!(
        picture_of(&vault, &records, &[8; 16]),
        PictureState::Removed
    );
}

#[test]
fn a_blob_without_a_record_is_not_yet_here() {
    let dir = tempfile::tempdir().unwrap();
    let vault = vault_in(dir.path());
    let records = Records::default();
    write_new_object(&vault, ObjectKind::Blob, &object(9), b"early").unwrap();
    assert_eq!(picture_of(&vault, &records, &[9; 16]), PictureState::NotYet);
}
