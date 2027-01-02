//! The gate's rules, call by call.

use std::sync::{Arc, Mutex};

use super::{Gate, GatedFolder};
use crate::testkit::{self, page};
use crate::{Expect, Remote, SyncError, Versioned};

/// A boxed answer to "is the folder open?".
type Asks = Box<dyn FnMut() -> Gate + Send>;

/// A gate that gives `answers` in turn, then "open", and counts the questions.
fn gate(answers: &[Gate]) -> (Asks, Arc<Mutex<usize>>) {
    let asked = Arc::new(Mutex::new(0));
    let count = Arc::clone(&asked);
    let answers = answers.to_vec();
    let next = move || {
        let mut n = count.lock().unwrap();
        let answer = answers.get(*n).copied().unwrap_or(Gate::Open);
        *n += 1;
        answer
    };
    (Box::new(next), asked)
}

/// Whether `result` is the error that goes with `answer`.
fn gave_way<T>(result: &Result<T, SyncError>, answer: Gate) -> bool {
    match answer {
        Gate::Closed => matches!(result, Err(SyncError::NoAccess)),
        Gate::Open | Gate::Unknown => matches!(result, Err(SyncError::Offline(_))),
    }
}

#[test]
fn follows_the_remote_contract_while_open() {
    let dir = tempfile::tempdir().unwrap();
    let (open, _) = gate(&[]);
    testkit::contract(&mut Versioned::new(GatedFolder::new(dir.path(), open)));
}

#[test]
fn a_listing_counts_only_when_open_before_and_after() {
    let dir = tempfile::tempdir().unwrap();
    for shut in [Gate::Closed, Gate::Unknown] {
        for answers in [vec![shut], vec![Gate::Open, shut]] {
            for root in [dir.path().to_path_buf(), dir.path().join("gone")] {
                let listed = GatedFolder::new(root, gate(&answers).0).list();
                assert!(gave_way(&listed, shut), "{answers:?} {listed:?}");
            }
        }
    }
    let gone = GatedFolder::new(dir.path().join("gone"), gate(&[]).0).list();
    assert!(matches!(gone, Err(SyncError::Vanished)), "{gone:?}");
}

#[test]
fn every_error_gives_way_to_a_folder_not_known_to_be_open() {
    let dir = tempfile::tempdir().unwrap();
    let there = format!("v2/{}", page(1));
    GatedFolder::new(dir.path(), gate(&[]).0)
        .put(&there, b"x", &Expect::Absent)
        .unwrap();
    let stale = Expect::Rev("stale".to_owned());
    for shut in [Gate::Closed, Gate::Unknown] {
        let mut remote = GatedFolder::new(dir.path(), gate(&[shut; 5]).0);
        let missing = remote.get("v2/vault.json");
        assert!(gave_way(&missing, shut), "not found: {missing:?}");
        let exists = remote.put(&there, b"y", &Expect::Absent);
        assert!(gave_way(&exists, shut), "conflict: {exists:?}");
        let changed = remote.put(&there, b"y", &stale);
        assert!(gave_way(&changed, shut), "conflict: {changed:?}");
        let kept = remote.delete(&there, "stale");
        assert!(gave_way(&kept, shut), "conflict: {kept:?}");
        let refused = remote.get("../x");
        assert!(gave_way(&refused, shut), "protocol: {refused:?}");
    }
    let mut open = GatedFolder::new(dir.path(), gate(&[]).0);
    assert!(matches!(
        open.get("v2/vault.json"),
        Err(SyncError::NotFound(_))
    ));
    assert!(matches!(
        open.delete(&there, "stale"),
        Err(SyncError::Conflict(_))
    ));
}

#[test]
fn a_write_asks_first_and_a_read_that_works_asks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (open, asked) = gate(&[Gate::Open; 2]);
    let mut remote = GatedFolder::new(dir.path(), open);
    let path = format!("v2/{}", page(1));
    let rev = remote.put(&path, b"x", &Expect::Absent).unwrap();
    remote.get(&path).unwrap();
    assert_eq!(*asked.lock().unwrap(), 1, "only the write");
    remote.delete(&path, &rev).unwrap();
    assert_eq!(*asked.lock().unwrap(), 2, "and the deletion");
}

#[test]
fn nothing_is_written_or_deleted_while_closed() {
    let dir = tempfile::tempdir().unwrap();
    let path = format!("v2/{}", page(1));
    let rev = GatedFolder::new(dir.path(), gate(&[]).0)
        .put(&path, b"x", &Expect::Absent)
        .unwrap();
    for shut in [Gate::Closed, Gate::Unknown] {
        let mut remote = GatedFolder::new(dir.path(), gate(&[shut; 3]).0);
        let other = format!("v2/{}", page(2));
        assert!(remote.put(&other, b"y", &Expect::Absent).is_err());
        assert!(!dir.path().join(&other).exists(), "{shut:?}: not written");
        assert!(remote.delete(&path, &rev).is_err());
        assert!(dir.path().join(&path).exists(), "{shut:?}: not deleted");
    }
}
