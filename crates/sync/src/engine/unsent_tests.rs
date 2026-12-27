//! Which image blobs a round names as still to be uploaded: refused, offline or not reached,
//! but never one that is only damaged on a side.

use std::collections::BTreeSet;
use std::time::Instant;

use super::blob_tests::{Refusing, blob};
use crate::testkit::{DAMAGED, Replica, page};
use crate::{MemoryRemote, SyncReport, sync_until};

/// `inner`, answering the blobs of `protocol` with a refusal and those of `offline` offline.
fn refusing<'a>(
    inner: &'a mut MemoryRemote,
    protocol: &[String],
    offline: &[String],
) -> Refusing<'a> {
    Refusing {
        inner,
        refuse: offline.iter().cloned().collect(),
        all_blobs: false,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::from_iter(protocol.iter().cloned()),
    }
}

#[test]
fn a_refused_and_an_offline_blob_are_unsent_until_they_are_taken() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    for n in 1..=3 {
        a.write(&blob(n), b"picture");
    }
    let mut store = MemoryRemote::new();
    for _ in 0..2 {
        let report = a
            .sync(&mut refusing(&mut store, &[blob(1)], &[blob(2)]))
            .unwrap();
        assert_eq!(report.unsent_blobs, [blob(1), blob(2)], "{report:?}");
        assert_eq!(report.failed, [blob(1)], "only the refused one failed");
        a.restart();
    }
    let report = a.sync(&mut store).unwrap();
    assert_eq!(report.unsent_blobs, [""; 0], "both went up");
}

#[test]
fn a_blob_the_deadline_does_not_reach_is_unsent_and_a_page_is_not_named() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    a.write(&blob(1), b"picture");
    a.edit(&page(1), "one");
    let mut store = MemoryRemote::new();
    let now = Instant::now();
    let late = |at: &mut Replica, place: &mut MemoryRemote| -> SyncReport {
        sync_until(&at.root, place, &mut at.state, &mut at.kept, now).unwrap()
    };
    let report = late(&mut a, &mut store);
    assert_eq!(report.unsent_blobs, [blob(1)], "{report:?}");
    a.sync(&mut store).unwrap();
    let again = late(&mut a, &mut store);
    assert!(again.skipped.contains(&blob(1)), "not reached either");
    assert_eq!(again.unsent_blobs, [""; 0], "but the place holds it");
}

#[test]
fn a_changed_blob_the_place_refuses_is_unsent() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut store = MemoryRemote::new();
    a.write(&blob(1), b"picture");
    a.sync(&mut store).unwrap();
    a.write(&blob(1), b"emptied");
    let report = a.sync(&mut refusing(&mut store, &[blob(1)], &[])).unwrap();
    assert_eq!(report.unsent_blobs, [blob(1)], "{report:?}");
}

#[test]
fn a_blob_that_waits_to_come_down_or_is_damaged_is_not_unsent() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let mut store = MemoryRemote::new();
    a.write(&blob(2), b"picture");
    a.write(&blob(3), b"picture");
    a.sync(&mut store).unwrap();
    store.store(&blob(1), b"theirs");
    store.store(&blob(2), DAMAGED);
    a.write(&blob(2), DAMAGED);
    a.write(&blob(3), DAMAGED);
    let refused = [blob(1), blob(2), blob(3)];
    let report = a.sync(&mut refusing(&mut store, &refused, &[])).unwrap();
    assert_eq!(report.failed, refused, "all three are named");
    assert_eq!(report.unsent_blobs, [""; 0], "none is ours to send");
}
