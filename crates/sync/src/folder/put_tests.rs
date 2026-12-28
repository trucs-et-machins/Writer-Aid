//! What a writer is told when a put fails: only a file that is there is a conflict.

use std::fs;

use super::{FolderRemote, make_parent};
use crate::{Expect, Remote as _, SyncError};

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
