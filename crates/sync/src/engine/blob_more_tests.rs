//! Blobs that a permanent refusal or an oversize download keeps back: the blobs behind them
//! still go on, round after round.

use std::collections::BTreeSet;

use super::blob_tests::{Refusing, blob, round};
use crate::dropbox::fake::{APP_KEY, Fake};
use crate::dropbox::{DropboxRemote, RefreshToken};
use crate::layout;
use crate::testkit::{Replica, built, page};
use crate::{Expect, MemoryRemote, Remote as _, Versioned};

#[test]
fn a_refused_blob_never_starves_the_blobs_behind_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(1), blob(2)];
    for path in &blobs {
        replica.write(path, b"bytes");
    }
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::new(),
        all_blobs: false,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::from([blob(1)]),
    };
    for number in 1..=5 {
        let (result, report) = round(&mut replica, &mut remote, &blobs);
        result.unwrap();
        assert_eq!(report.failed, [blob(1)], "round {number}: blob 1 named");
        if number == 1 {
            assert!(report.uploaded.contains(&blob(2)), "blob 2 sent in round 1");
        }
    }
    assert!(remote.inner.content(&blob(2)).is_some(), "blob 2 arrived");
    assert!(
        remote.inner.content(&blob(1)).is_none(),
        "blob 1 never arrived"
    );
}

#[test]
fn a_blob_that_always_gets_a_5xx_never_starves_the_blobs_behind_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(1), blob(2)];
    for path in &blobs {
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
    for number in 1..=5 {
        let (result, report) = round(&mut replica, &mut remote, &blobs);
        result.unwrap();
        assert!(
            report.failed.is_empty(),
            "round {number}: offline, not failed"
        );
        assert!(
            report.skipped.contains(&blob(1)),
            "round {number}: blob 1 waits"
        );
        if number == 1 {
            assert!(report.uploaded.contains(&blob(2)), "blob 2 sent in round 1");
        }
    }
    assert!(remote.inner.content(&blob(2)).is_some(), "blob 2 arrived");
}

#[test]
fn an_oversized_blob_from_dropbox_waits_and_the_pages_go_on() {
    let fake = Fake::new();
    let refresh = RefreshToken::new("refresh-0".to_owned());
    let mut remote = Versioned::new(DropboxRemote::new(fake, APP_KEY, refresh));
    remote
        .put(&page(1), &built("one", None), &Expect::Absent)
        .unwrap();
    remote
        .put(&page(2), &built("two", None), &Expect::Absent)
        .unwrap();
    let oversize = vec![0_u8; usize::try_from(layout::blob_limit()).unwrap() + 1];
    remote.put(&blob(1), &oversize, &Expect::Absent).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(1)];
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.unwrap();
    assert!(report.downloaded.contains(&page(1)), "page 1 came down");
    assert!(report.downloaded.contains(&page(2)), "page 2 came down");
    assert_eq!(report.failed, [blob(1)], "the oversize blob waits");
    assert!(!replica.root.join(blob(1)).exists(), "nothing was written");
}

#[test]
fn a_blob_that_gets_through_between_two_offline_ones_resets_the_count() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    let blobs = [blob(1), blob(2), blob(3), blob(4)];
    for path in &blobs {
        replica.write(path, b"bytes");
    }
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::from([blob(1), blob(3)]),
        all_blobs: false,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::new(),
    };
    let (result, report) = round(&mut replica, &mut remote, &blobs);
    result.unwrap();
    assert!(
        report.failed.is_empty(),
        "an offline blob is waiting, not failed"
    );
    assert!(report.skipped.contains(&blob(1)), "blob 1 waits");
    assert!(report.skipped.contains(&blob(3)), "blob 3 waits");
    assert!(
        remote.inner.content(&blob(4)).is_some(),
        "blob 4 is tried after two offline blobs split by one that went through"
    );
    assert!(remote.inner.content(&blob(2)).is_some(), "blob 2 arrived");
}

#[test]
fn a_vault_without_images_asks_the_remote_for_no_blob() {
    let dir = tempfile::tempdir().unwrap();
    let mut replica = Replica::new(dir.path(), "a");
    replica.write(&page(1), b"bytes");
    let mut store = MemoryRemote::new();
    let mut remote = Refusing {
        inner: &mut store,
        refuse: BTreeSet::new(),
        all_blobs: false,
        pages_offline: false,
        asked: Vec::new(),
        protocol: BTreeSet::new(),
    };
    let (result, report) = round(&mut replica, &mut remote, &[]);
    result.unwrap();
    assert!(
        remote.asked.is_empty(),
        "no blob request in a vault without images"
    );
    assert!(report.uploaded.contains(&page(1)), "the page went up");
    assert!(report.failed.is_empty() && report.skipped.is_empty());
}
