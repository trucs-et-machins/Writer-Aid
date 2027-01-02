//! What a writer is told when a put fails: only a file that is there is a conflict.

use std::fs::{self, File};
use std::time::Duration;

use super::{FolderRemote, make_parent};
use crate::{Expect, Remote as _, SyncError};
use wa_vault::fsx::write_atomic;

/// The file or folder that the system refused, if `result` is that kind of error.
fn refused<T>(result: &Result<T, SyncError>) -> Option<&str> {
    match result {
        Err(SyncError::Io {
            path,
            source: _source,
        }) => Some(path),
        _ => None,
    }
}

#[test]
fn a_drive_unplugged_before_the_write_is_an_error_and_its_folder_is_not_made() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("unplugged");
    let made = make_parent(&root, &root.join("v2").join("pages").join("x.wa"));
    assert_eq!(refused(&made), Some("v2"), "{made:?}");
    assert!(!root.exists(), "never created");
}

/// The name fits, but not with the ending of the temporary file: the write itself fails.
#[test]
fn a_write_the_system_refuses_is_no_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let name = "n".repeat(255);
    let put = remote.put(&format!("v2/{name}"), b"new", &Expect::Absent);
    assert_eq!(refused(&put), Some(name.as_str()), "{put:?}");
    let left = fs::read_dir(dir.path().join("v2")).unwrap();
    assert_eq!(left.count(), 0, "nothing written");
}

#[test]
fn a_root_that_is_no_folder_is_vanished_and_one_that_cannot_be_looked_at_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    write_atomic(&file, b"not a folder").unwrap();
    let listed = FolderRemote::new(&file).list();
    assert!(matches!(listed, Err(SyncError::Vanished)), "{listed:?}");
    let unseen = FolderRemote::new(file.join("inside")).list();
    assert_eq!(refused(&unseen), Some("the sync folder"), "{unseen:?}");
}

/// The lock that every create takes holds the writer up between its look and its write.
#[test]
fn a_file_that_appears_while_a_writer_creates_it_is_a_conflict_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("v3");
    fs::create_dir_all(&folder).unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let held = File::open(&folder).unwrap();
    held.lock().unwrap();
    let put = std::thread::scope(|scope| {
        let late = scope.spawn(|| remote.put("v3/vault.json", b"late", &Expect::Absent));
        std::thread::sleep(Duration::from_millis(500));
        write_atomic(&folder.join("vault.json"), b"first").unwrap();
        held.unlock().unwrap();
        late.join().unwrap()
    });
    assert!(matches!(put, Err(SyncError::Conflict(_))), "{put:?}");
    let there = fs::read(folder.join("vault.json")).unwrap();
    assert_eq!(there, b"first", "never overwritten");
}
