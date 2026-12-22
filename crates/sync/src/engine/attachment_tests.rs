//! Attachment metadata is write-once (ADR 0027): live, then at most gone. A gone marker wins
//! over a live record in either direction, with no copy kept beside it.

use crate::MemoryRemote;
use crate::testkit::Replica;

fn attachment() -> String {
    format!("attachments/{:026}.wa", 1)
}

#[test]
fn a_gone_marker_on_the_remote_replaces_our_live_record_without_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = attachment();
    laptop.write(&path, b"gone marker");
    laptop.sync(&mut remote).unwrap();
    phone.write(&path, b"live record");
    let report = phone.sync(&mut remote).unwrap();
    assert!(report.failed.is_empty(), "{report:?}");
    assert_eq!(phone.read(&path).as_deref(), Some(&b"gone marker"[..]));
    assert!(phone.kept.versions.is_empty(), "no copy of the live record");
}

#[test]
fn our_gone_marker_replaces_a_live_record_on_the_remote_without_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = attachment();
    phone.write(&path, b"live record");
    phone.sync(&mut remote).unwrap();
    laptop.write(&path, b"gone marker");
    let report = laptop.sync(&mut remote).unwrap();
    assert!(report.failed.is_empty(), "{report:?}");
    assert!(
        laptop.kept.versions.is_empty(),
        "no copy of the live record"
    );
    let (on_remote, _rev) = crate::remote::Remote::get(&mut remote, &path).unwrap();
    assert_eq!(on_remote, b"gone marker", "the gone marker is sent");
}
