//! A round with image blobs: blobs go last, and one refused blob waits without stalling the
//! rest. These drive the round directly, with a remote that refuses chosen blobs.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::{Round, SyncReport, objects};
use crate::error::SyncError;
use crate::layout;
use crate::local;
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::testkit::{Replica, page};
use crate::{MemoryRemote, RemoteError};

pub(super) fn blob(n: usize) -> String {
    format!("blobs/{n:026}.wa")
}

/// A memory remote that answers Offline for the blobs it refuses, or for all of them, and
/// records each blob it is asked for.
pub(super) struct Refusing<'a> {
    pub(super) inner: &'a mut MemoryRemote,
    pub(super) refuse: BTreeSet<String>,
    pub(super) all_blobs: bool,
    pub(super) pages_offline: bool,
    pub(super) asked: Vec<String>,
    /// Blobs answered with a per-file refusal (Protocol), not Offline.
    pub(super) protocol: BTreeSet<String>,
}

impl Refusing<'_> {
    fn gate(&mut self, path: &str) -> Result<(), RemoteError> {
        if !layout::is_blob(path) {
            if self.pages_offline {
                return Err(SyncError::Offline("pages".to_owned()));
            }
            return Ok(());
        }
        self.asked.push(path.to_owned());
        if self.protocol.contains(path) {
            return Err(SyncError::Protocol("refused".to_owned()));
        }
        if self.all_blobs || self.refuse.contains(path) {
            Err(SyncError::Offline("429".to_owned()))
        } else {
            Ok(())
        }
    }
}

impl Remote for Refusing<'_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.inner.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.gate(path)?;
        self.inner.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.gate(path)?;
        self.inner.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.inner.delete(path, rev)
    }
}

/// One round over `blobs` (vault paths) and the page folders, against `remote`.
pub(super) fn round(
    replica: &mut Replica,
    remote: &mut dyn Remote,
    blobs: &[String],
) -> (Result<(), SyncError>, SyncReport) {
    let mut local = local::scan(&replica.root, replica.state.blobs())
        .unwrap()
        .hashes;
    let found = local::scan_paths(&replica.root, blobs, replica.state.blobs());
    local.extend(found.hashes);
    let listed: BTreeMap<String, RemoteEntry> = remote
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.path.clone(), entry))
        .collect();
    let mut round = Round {
        root: &replica.root,
        remote,
        state: &mut replica.state,
        sink: &mut replica.kept,
        report: SyncReport::default(),
        deadline: Instant::now() + Duration::from_secs(60),
    };
    let result = objects::objects(&mut round, &local, &listed);
    (result, round.report)
}

fn position(list: &[String], path: &str) -> usize {
    list.iter().position(|it| it == path).unwrap()
}

#[test]
fn a_round_sends_pages_before_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(2), blob(1)];
    for path in [page(1), page(2)].iter().chain(&blobs) {
        replica.write(path, b"bytes");
    }
    let mut remote = MemoryRemote::new();
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.unwrap();
    for name in [page(1), page(2), blob(1), blob(2)] {
        assert!(report.uploaded.contains(&name), "{name} sent");
    }
    assert!(position(&report.uploaded, &page(2)) < position(&report.uploaded, &blob(1)));
    assert!(position(&report.uploaded, &page(1)) < position(&report.uploaded, &blob(2)));
}

#[test]
fn a_round_receives_pages_before_blobs() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    for path in [blob(1), page(1), blob(2), page(2)] {
        remote.store(&path, b"bytes");
    }
    let blobs = [blob(1), blob(2)];
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.unwrap();
    assert_eq!(report.downloaded.len(), 4, "all four received");
    assert!(position(&report.downloaded, &page(2)) < position(&report.downloaded, &blob(1)));
}

#[test]
fn a_refused_blob_waits_and_the_others_go_on() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(1), blob(2), blob(3)];
    for path in [page(1), page(2)].iter().chain(&blobs) {
        replica.write(path, b"bytes");
    }
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::from([blob(1)]),
        all_blobs: false,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::new(),
    };
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.expect("a blob's refusal does not fail the round");
    assert!(report.uploaded.contains(&page(1)), "pages still sent");
    assert!(report.uploaded.contains(&page(2)), "pages still sent");
    assert_eq!(remote.asked, blobs, "one Offline does not stop the others");
    assert!(
        report.failed.is_empty(),
        "an offline blob is waiting, not failed"
    );
    assert!(report.skipped.contains(&blob(1)), "blob 1 waits");
    assert!(report.uploaded.contains(&blob(2)), "blob 2 sent");
    assert!(report.uploaded.contains(&blob(3)), "blob 3 sent");
    let (again_result, again) = round(&mut replica, &mut store, &blobs);
    again_result.unwrap();
    assert!(again.uploaded.contains(&blob(1)), "blob 1 sent next round");
    assert!(again.failed.is_empty(), "nothing waits any more");
}

#[test]
fn offline_stops_the_blobs_after_two_in_a_row() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs: Vec<String> = (1..=20).map(blob).collect();
    replica.write(&page(1), b"bytes");
    for path in &blobs {
        replica.write(path, b"bytes");
    }
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::new(),
        all_blobs: true,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::new(),
    };
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.unwrap();
    assert_eq!(remote.asked.len(), 2, "two attempts, then the rest wait");
    assert!(report.uploaded.contains(&page(1)), "the page went on");
    assert!(
        report.failed.is_empty(),
        "offline blobs wait, they are not failed"
    );
    assert_eq!(report.skipped.len(), 20, "every blob waits");
}

#[test]
fn an_offline_page_still_ends_the_round() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    replica.write(&page(1), b"bytes");
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::new(),
        all_blobs: false,
        pages_offline: true,
        asked: Vec::new(),
        protocol: BTreeSet::new(),
    };
    let (result, _report) = round(&mut replica, &mut remote, &[]);
    assert!(
        matches!(result, Err(SyncError::Offline(_))),
        "non-blob files keep today's behaviour"
    );
}
