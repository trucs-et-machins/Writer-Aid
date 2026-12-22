//! Two copies of one image blob whose contents differ (ADR 0027): the sink says so, the blob
//! is named failed, and neither copy is touched or kept beside the other.

use super::blob_tests::blob;
use crate::MemoryRemote;
use crate::testkit::Replica;

#[test]
fn two_blobs_of_one_id_with_other_contents_are_named_failed_and_neither_is_touched() {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Replica::new(dir.path(), "laptop");
    let mut phone = Replica::new(dir.path(), "phone");
    let mut remote = MemoryRemote::default();
    let path = blob(1);
    laptop.write(&path, b"laptop bytes");
    laptop.sync(&mut remote).unwrap();
    phone.write(&path, b"phone bytes");
    phone.kept.same_images = Some(false);
    let before = remote.snapshot();
    let report = phone.sync(&mut remote).unwrap();
    assert_eq!(report.failed, std::slice::from_ref(&path), "named failed");
    assert_eq!(phone.read(&path).as_deref(), Some(&b"phone bytes"[..]));
    assert_eq!(remote.snapshot(), before, "the remote is not written");
    assert!(phone.kept.versions.is_empty(), "no copy kept beside it");
}
