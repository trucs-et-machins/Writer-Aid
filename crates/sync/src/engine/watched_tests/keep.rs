//! What must be safe before a version goes: a copy that changes or a page typed in while the
//! remote is looked at, damaged versions, and a sink that says no more than it must.

use super::{Plain, Watched, plain_round, type_in};
use crate::engine::blob_tests::blob;
use crate::testkit::{DAMAGED, Replica, built, page, text};
use crate::{ConflictSink as _, Fault, MemoryRemote, SyncError, sync_once};

/// A synced device whose page says "ours", and the remote.
fn synced(dir: &std::path::Path) -> (Replica, MemoryRemote) {
    let mut a = Replica::new(dir, "a");
    let mut remote = MemoryRemote::new();
    a.write(&page(1), &built("ours", None));
    a.settle(&mut remote);
    (a, remote)
}

fn shadow(n: usize) -> String {
    page(n).replace(".wa", " (conflicted copy).wa")
}

fn has(remote: &MemoryRemote, wanted: &str) -> bool {
    let files = remote.snapshot();
    let mut pages = files.iter().filter(|(path, _)| path.starts_with("pages/"));
    pages.any(|(_, bytes)| text(bytes) == wanted)
}

#[test]
fn ours_stays_when_its_copy_changes_and_the_vault_locks_during_the_look() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    remote.store(&page(1), &built("theirs", None));
    let (root, mut looks) = (a.root.clone(), 0);
    let mut watch = Watched::with(&mut remote, |call, path, _| {
        if call == "get" && path.starts_with("pages/") && path != page(1) {
            type_in(&root, path, &built("scratch", None));
            looks += 1;
        }
    });
    let report = plain_round(&mut a, &mut watch, 1, None);
    drop(watch);
    assert_eq!(looks, 1, "the copy was looked up");
    assert_eq!(a.text(&page(1)).unwrap(), "ours", "nothing holds it now");
    assert_eq!(report.skipped, [page(1)], "the page waits");
    a.settle(&mut remote);
    for owed in ["ours", "theirs", "scratch"] {
        assert!(has(&remote, owed), "{owed}");
    }
}

/// A conflict file holds a deletion our page is not built on, and our page has its copy.
/// `meanwhile` runs after each download: the working copy, the path and the copy's, the remote.
fn deleted_in_a_conflict_file(
    meanwhile: impl Fn(&std::path::Path, (&str, &str), &mut MemoryRemote),
) -> (tempfile::TempDir, Replica, MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    let (ours, gone) = (a.read(&page(1)).unwrap(), built("gone", None));
    let copy = a.kept.keep(&page(1), &ours, &gone).unwrap().unwrap();
    a.settle(&mut remote);
    remote.store(&shadow(1), &gone);
    let root = a.root.clone();
    let mut watch = Watched::with(&mut remote, |call, path, inner| {
        if call == "get" {
            meanwhile(&root, (path, &copy), inner);
        }
    });
    a.sync(&mut watch).unwrap();
    assert!(watch.calls.contains(&format!("get {copy}")), "looked up");
    drop(watch);
    (dir, a, remote)
}

#[test]
fn a_page_typed_in_meanwhile_is_not_replaced_by_a_conflict_file() {
    let typed = built("typed meanwhile", None);
    let (_dir, mut a, mut remote) = deleted_in_a_conflict_file(|root, (asked, copy), _| {
        if asked == copy {
            type_in(root, &page(1), &typed);
        }
    });
    assert_eq!(a.text(&page(1)).unwrap(), "typed meanwhile", "still here");
    a.settle(&mut remote);
    assert!(has(&remote, "typed meanwhile"), "and safe there");
}

#[test]
fn a_page_whose_copy_differs_on_the_remote_is_not_replaced_by_a_conflict_file() {
    let scratch = built("scratch", None);
    let (_dir, mut a, mut remote) = deleted_in_a_conflict_file(|_, (asked, copy), inner| {
        if asked == shadow(1) {
            inner.store(copy, &scratch);
        }
    });
    assert_eq!(a.text(&page(1)).unwrap(), "ours", "it waits");
    assert!(remote.content(&shadow(1)).is_some(), "and so does the file");
    a.settle(&mut remote);
    for owed in ["ours", "scratch"] {
        assert!(has(&remote, owed), "{owed}");
    }
}

#[test]
fn a_damaged_conflict_file_without_an_original_goes_only_once_it_is_kept_there() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    remote.store(&shadow(2), DAMAGED);
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.skipped, [shadow(2)], "its copy is only here");
    assert_eq!(remote.content(&shadow(2)), Some(DAMAGED), "not deleted");
    a.settle(&mut remote);
    assert_eq!(remote.content(&shadow(2)), None, "taken in");
    assert!(has(&remote, &text(DAMAGED)), "after its copy arrived");
}

#[test]
fn an_edited_page_is_sent_over_a_damaged_one_only_once_its_copy_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    a.edit(&page(1), "edited");
    remote.store(&page(1), DAMAGED);
    let report = plain_round(&mut a, &mut remote, 9, None);
    assert!(report.failed.is_empty(), "nothing fails: {report:?}");
    assert_eq!(report.skipped, [page(1)], "its copy is only here");
    assert_eq!(remote.content(&page(1)), Some(DAMAGED), "not replaced yet");
    plain_round(&mut a, &mut remote, 9, None);
    let there = text(remote.content(&page(1)).unwrap());
    assert_eq!(there, "edited", "the writer's edit goes up");
    assert!(has(&remote, &text(DAMAGED)), "the damaged one is kept");
}

/// As the app does with a version nobody can read: it is set aside here, with no copy to send.
#[test]
fn an_edited_page_is_sent_at_once_over_a_damaged_one_set_aside_here() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    a.edit(&page(1), "edited");
    remote.store(&page(1), DAMAGED);
    let mut sink = Plain {
        damaged: Some(Vec::new()),
        ..Plain::new(&mut a.kept, 9, None)
    };
    let report = sync_once(&a.root, &mut remote, &mut a.state, &mut sink).unwrap();
    assert_eq!(sink.damaged, Some(vec![DAMAGED.to_vec()]), "set aside");
    assert_eq!(report.uploaded, [page(1)], "in the same round");
    assert_eq!(text(remote.content(&page(1)).unwrap()), "edited");
}

#[test]
fn a_sink_that_says_no_more_gets_the_usual_decision() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    a.write(&blob(1), b"picture");
    a.settle(&mut remote);
    remote.store(&page(1), &built("theirs", None));
    remote.store(&blob(1), b"gone, purged elsewhere");
    let report = plain_round(&mut a, &mut remote, 9, None);
    assert!(!report.failed.contains(&blob(1)), "no clash: {report:?}");
    let image = a.read(&blob(1)).unwrap();
    assert_eq!(image, b"gone, purged elsewhere", "the purge arrives");
    plain_round(&mut a, &mut remote, 9, None);
    let here = a.text(&page(1)).unwrap();
    assert_eq!(here, "theirs", "an untouched page gives way");
    assert!(has(&remote, "ours"), "and is kept");
}

#[test]
fn a_remote_that_goes_offline_during_the_look_ends_the_round_and_replaces_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut remote) = synced(dir.path());
    remote.store(&page(1), &built("theirs", None));
    let mut watch = Watched::with(&mut remote, |call, path, inner| {
        if call == "get" && path == page(1) {
            inner.fail_next(Fault::Offline);
        }
    });
    let result = a.sync(&mut watch);
    drop(watch);
    assert!(matches!(result, Err(SyncError::Offline(_))), "{result:?}");
    assert_eq!(a.text(&page(1)).unwrap(), "ours", "not replaced");
    a.settle(&mut remote);
    assert!(has(&remote, "ours") && has(&remote, "theirs"), "both kept");
}
