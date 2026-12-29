//! What the app is told about a sync state: how much waits here, how much waits there, and
//! what is still known.

use std::fs::{self, File};

use super::{Base, SyncState};
use crate::encode::content_hash;
use crate::remote::RemoteEntry;
use crate::testkit::{DAMAGED, Replica, page};
use crate::{MemoryRemote, Remote as _};
use wa_vault::fsx::write_atomic;

/// A file the remote lists at `path` and `rev`.
fn listed(path: &str, rev: &str) -> RemoteEntry {
    RemoteEntry {
        path: path.to_owned(),
        rev: rev.to_owned(),
        size: 1,
        unreadable: false,
    }
}

#[test]
fn only_files_written_there_since_the_last_sync_count_as_changed_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut state = SyncState::load(dir.path().join("state.json")).unwrap();
    for path in ["vault.json", &page(1), &page(2)] {
        let base = Base {
            hash: "h".to_owned(),
            rev: "r1".to_owned(),
        };
        state.set_base(path, base).unwrap();
    }
    let cases = [
        (listed(&page(1), "r1"), 0, "still as synced"),
        (listed(&page(1), "r2"), 1, "written again"),
        (listed(&page(3), "r1"), 1, "new there"),
        (RemoteEntry::unreadable(page(1)), 1, "may have changed"),
        (listed("vault.json", "r1"), 0, "the same header"),
        (listed("vault.json", "r2"), 0, "the header never counts"),
    ];
    for (entry, count, why) in &cases {
        assert_eq!(
            state.changed_there(std::slice::from_ref(entry)),
            *count,
            "{why}"
        );
    }
    let all = [
        listed("vault.json", "r2"),
        listed(&page(1), "r2"),
        listed(&page(2), "r1"),
        listed(&page(3), "r1"),
        listed(&page(4), "r1"),
    ];
    assert_eq!(state.changed_there(&all), 3, "each changed file once");
    assert_eq!(state.changed_there(&[]), 0, "a missing file is no change");
}

#[test]
fn a_file_that_cannot_be_read_counts_as_unsent() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    let blob = root.join("blobs/0123456789abcdefghjkmnpqrs.wa");
    fs::create_dir_all(blob.parent().unwrap()).unwrap();
    let long = File::create(&blob).unwrap();
    long.set_len(crate::layout::blob_limit() + 1).unwrap();
    write_atomic(&root.join("vault.json"), b"header").unwrap();
    let mut state = SyncState::load(dir.path().join("state.json")).unwrap();
    assert_eq!(state.unsent(&root).unwrap(), 2, "a new one beside it");
    let base = Base {
        hash: content_hash(b"header"),
        rev: "r".to_owned(),
    };
    state.set_base("vault.json", base).unwrap();
    assert_eq!(state.unsent(&root).unwrap(), 1, "it alone, never zero");
}

#[test]
fn a_page_gone_on_both_sides_is_no_longer_known() {
    let dir = tempfile::tempdir().unwrap();
    let mut place = MemoryRemote::default();
    let mut laptop = Replica::new(dir.path(), "a");
    laptop.edit(&page(1), "gone soon");
    laptop.edit(&page(2), "stays");
    laptop.sync(&mut place).unwrap();
    assert!(laptop.state.knows(&page(1)), "synced");
    let (_bytes, rev) = place.get(&page(1)).unwrap();
    place.delete(&page(1), &rev).unwrap();
    fs::remove_file(laptop.root.join(page(1))).unwrap();
    laptop.sync(&mut place).unwrap();
    let saved = SyncState::load(&laptop.state_file).unwrap();
    assert!(!saved.knows(&page(1)), "its removal is synced");
    assert!(saved.knows(&page(2)), "the other page still is");
}

#[test]
fn a_folder_that_cannot_be_listed_is_an_error_never_nothing_to_send() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    write_atomic(&root.join("pages"), b"a file, not a folder").unwrap();
    let state = SyncState::load(dir.path().join("state.json")).unwrap();
    assert!(state.unsent(&root).is_err(), "not zero");
}

#[test]
fn unsent_blobs_are_the_image_files_never_agreed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    let blob = |n: usize| format!("blobs/{n:026}.wa");
    let mut state = SyncState::load(dir.path().join("state.json")).unwrap();
    assert_eq!(state.unsent_blobs(&root), 0, "no folder");
    for path in [&blob(1), &blob(2), &blob(3), &page(1), "blobs/notes.txt"] {
        write_atomic(&root.join(path), b"x").unwrap();
    }
    fs::create_dir_all(root.join(blob(4))).unwrap();
    assert_eq!(state.unsent_blobs(&root), 3, "files named as blobs");
    let base = Base {
        hash: "another hash".to_owned(),
        rev: "r".to_owned(),
    };
    state.set_base(&blob(1), base).unwrap();
    assert_eq!(state.unsent_blobs(&root), 2, "one was agreed");
}

#[cfg(unix)]
#[test]
fn linked_blobs_are_not_counted_as_unsent() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let (root, linked) = (dir.path().join("vault"), dir.path().join("linked"));
    let blob = "blobs/0123456789abcdefghjkmnpqrs.wa";
    let outside = dir.path().join("outside").join(blob);
    write_atomic(&outside, b"x").unwrap();
    fs::create_dir_all(root.join("blobs")).unwrap();
    symlink(&outside, root.join(blob)).unwrap();
    fs::create_dir_all(&linked).unwrap();
    symlink(outside.parent().unwrap(), linked.join("blobs")).unwrap();
    let state = SyncState::load(dir.path().join("state.json")).unwrap();
    assert_eq!(state.unsent_blobs(&root), 0, "a linked file");
    assert_eq!(state.unsent_blobs(&linked), 0, "a linked folder");
}

#[test]
fn only_the_very_bytes_both_sides_hold_are_agreed() {
    let dir = tempfile::tempdir().unwrap();
    let mut place = MemoryRemote::default();
    let mut laptop = Replica::new(dir.path(), "a");
    laptop.edit(&page(1), "synced");
    laptop.sync(&mut place).unwrap();
    let synced = fs::read(laptop.root.join(page(1))).unwrap();
    assert!(laptop.state.agrees(&page(1), &synced), "as synced");
    assert!(!laptop.state.agrees(&page(1), b"edited"), "changed since");
    assert!(!laptop.state.agrees(&page(2), &synced), "never synced");
}

#[test]
fn a_page_to_send_again_replaces_a_damaged_one_there() {
    let dir = tempfile::tempdir().unwrap();
    let mut place = MemoryRemote::default();
    let mut laptop = Replica::new(dir.path(), "a");
    laptop.edit(&page(1), "sound");
    laptop.sync(&mut place).unwrap();
    let sound = fs::read(laptop.root.join(page(1))).unwrap();
    place.store(&page(1), DAMAGED);
    let waiting = laptop.sync(&mut place).unwrap();
    assert_eq!(waiting.failed, [page(1)], "named, and left alone");
    laptop.state.send_again(&page(1)).unwrap();
    laptop.settle(&mut place);
    assert_eq!(place.get(&page(1)).unwrap().0, sound, "ours is there");
}
