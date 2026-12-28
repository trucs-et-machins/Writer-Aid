//! What a round asks of the remote: nothing for unchanged files, and no more than it has to
//! for an image that only looks changed. The header is agreed once, then left in peace.

use super::Watched;
use crate::engine::blob_tests::blob;
use crate::layout::HEADER;
use crate::testkit::{Replica, page};
use crate::{Fault, MemoryRemote, SyncError, SyncReport};

/// All a round asks when neither side changed.
const QUIET: [&str; 2] = ["list", "get vault.json"];

/// A device that holds a header, a page and an image, all synced.
fn synced(dir: &std::path::Path) -> (Replica, MemoryRemote) {
    let mut a = Replica::new(dir, "a");
    let mut remote = MemoryRemote::new();
    a.edit(&page(1), "v1");
    a.write(&blob(1), b"picture");
    a.settle(&mut remote);
    (a, remote)
}

/// One round of `a`, and every call it made.
fn watched(a: &mut Replica, remote: &mut MemoryRemote) -> (SyncReport, Vec<String>) {
    let mut watch = Watched::new(remote);
    let report = a.sync(&mut watch).unwrap();
    (report, watch.calls)
}

#[test]
fn a_quiet_round_transfers_no_page_and_no_image() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    let (report, calls) = watched(&mut a, &mut remote);
    assert_eq!(report, SyncReport::default(), "nothing to report");
    assert_eq!(calls, QUIET, "only the listing and the header");
}

#[test]
fn the_same_image_in_other_bytes_on_one_side_is_agreed_and_neither_is_replaced() {
    for changed_here in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let (mut a, mut remote) = synced(dir.path());
        a.kept.same_images = Some(true);
        if changed_here {
            a.write(&blob(1), b"same picture, other bytes");
        } else {
            remote.store(&blob(1), b"same picture, other bytes");
        }
        let before = (a.files(), remote.snapshot());
        let report = a.sync(&mut remote).unwrap();
        assert_eq!(report, SyncReport::default(), "changed here {changed_here}");
        assert!(before == (a.files(), remote.snapshot()), "both stay");
        let (_, calls) = watched(&mut a, &mut remote);
        assert_eq!(calls, QUIET, "and are not compared again");
    }
}

#[test]
fn a_header_written_again_with_the_same_bytes_is_agreed_once() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    remote.store(HEADER, b"h");
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default());
    let (_, calls) = watched(&mut a, &mut remote);
    assert_eq!(calls, QUIET, "the next round is quiet");
    a.write(HEADER, b"new");
    a.sync(&mut remote).unwrap();
    let there = remote.content(HEADER);
    assert_eq!(there, Some(&b"new"[..]), "a one-sided change, not merged");
}

#[test]
fn a_header_is_named_as_waiting_only_when_it_could_not_be_sent() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    a.write(HEADER, b"new");
    remote.fail_next(Fault::Conflict);
    let refused = a.sync(&mut remote).unwrap();
    let waits = SyncReport {
        skipped: vec![HEADER.to_owned()],
        ..SyncReport::default()
    };
    assert_eq!(refused, waits, "the remote changed meanwhile");
    assert_eq!(remote.content(HEADER), Some(&b"h"[..]), "not replaced");
    let sent = SyncReport {
        uploaded: vec![HEADER.to_owned()],
        ..SyncReport::default()
    };
    assert_eq!(a.sync(&mut remote).unwrap(), sent, "sent, nothing waits");
}

#[test]
fn a_device_without_a_vault_and_an_empty_place_have_nothing_to_sync() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::joining(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    assert_eq!(a.sync(&mut remote).unwrap(), SyncReport::default());
    assert!(remote.snapshot().is_empty(), "nothing is made up");
}

#[test]
fn a_first_upload_claims_the_place_with_the_header_before_any_object() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "v1");
    let mut remote = MemoryRemote::new();
    let (_, calls) = watched(&mut a, &mut remote);
    let sent: Vec<&String> = calls.iter().filter(|it| it.starts_with("put")).collect();
    assert_eq!(sent, ["put vault.json", &format!("put {}", page(1))]);
}

#[test]
fn a_header_that_changed_since_the_listing_stops_the_round_before_any_change() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    a.edit(&page(1), "v2");
    remote.store(&page(2), b"theirs");
    let (here, mut there) = (a.files(), remote.snapshot());
    let mut watch = Watched::with(&mut remote, |call, _, inner| {
        if call == "list" {
            inner.store(HEADER, b"changed meanwhile");
        }
    });
    let stopped = a.sync(&mut watch);
    drop(watch);
    let conflict = matches!(&stopped, Err(SyncError::Conflict(path)) if path == HEADER);
    assert!(conflict, "{stopped:?}");
    there.insert(HEADER.to_owned(), b"changed meanwhile".to_vec());
    assert_eq!(a.files(), here, "nothing changed here");
    assert_eq!(remote.snapshot(), there, "nor there");
}
