//! A damaged image blob on one side, with the other side good (ADR 0027): the good copy wins
//! and the damaged local one is set aside; a good local copy is sent over a damaged remote
//! one; two damaged copies fail the blob. Nothing waits for ever.

use super::blob_tests::blob;
use crate::MemoryRemote;
use crate::remote::Remote;
use crate::testkit::Replica;

const GOOD: &[u8] = b"good picture bytes";
const BROKEN: &[u8] = b"damaged picture bytes";

#[test]
fn a_damaged_local_blob_is_set_aside_and_the_good_remote_one_taken() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = blob(1);
    laptop.write(&path, GOOD);
    laptop.sync(&mut remote).unwrap();
    phone.write(&path, BROKEN);
    let report = phone.sync(&mut remote).unwrap();
    assert!(report.failed.is_empty(), "{report:?}");
    assert_eq!(
        phone.read(&path).as_deref(),
        Some(GOOD),
        "the good copy is taken"
    );
    assert!(
        phone.kept.versions.iter().any(|(kept, _)| *kept == path),
        "the damaged copy is set aside"
    );
}

#[test]
fn a_good_local_blob_is_sent_over_a_damaged_remote_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = blob(1);
    laptop.write(&path, BROKEN);
    laptop.sync(&mut remote).unwrap();
    phone.write(&path, GOOD);
    let report = phone.sync(&mut remote).unwrap();
    assert!(report.failed.is_empty(), "{report:?}");
    let (on_remote, _rev) = remote.get(&path).unwrap();
    assert_eq!(on_remote, GOOD, "the good copy is sent");
}

#[test]
fn two_damaged_copies_of_one_blob_fail_and_neither_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = blob(1);
    laptop.write(&path, BROKEN);
    laptop.sync(&mut remote).unwrap();
    phone.write(&path, b"damaged too");
    let report = phone.sync(&mut remote).unwrap();
    assert_eq!(report.failed, std::slice::from_ref(&path), "named failed");
    assert!(report.conflicts.is_empty(), "no version gave way");
    assert!(phone.kept.versions.is_empty(), "and no copy is made");
    assert_eq!(phone.read(&path).as_deref(), Some(&b"damaged too"[..]));
    let (on_remote, _rev) = remote.get(&path).unwrap();
    assert_eq!(on_remote, BROKEN, "the remote copy is not replaced");
}

#[test]
fn a_damaged_blob_only_on_the_remote_is_named_failed_and_never_written() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = blob(1);
    laptop.write(&path, BROKEN);
    laptop.sync(&mut remote).unwrap();
    let report = phone.sync(&mut remote).unwrap();
    assert_eq!(report.failed, vec![path.clone()], "{report:?}");
    assert_eq!(phone.read(&path), None, "nothing is written into the vault");
}
