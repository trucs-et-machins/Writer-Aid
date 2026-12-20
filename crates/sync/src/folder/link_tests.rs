//! Symbolic links in a folder place are neither listed nor read.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;

use super::FolderRemote;
use crate::remote::{Expect, Remote};
use crate::testkit::page;
use crate::{SyncError, versioned::FORMAT_DIR};
use wa_vault::fsx::write_atomic;

/// A place with one real page, a page that links to a file outside it, and a layout
/// folder that links to a folder outside it.
fn planted() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("place");
    let outside = dir.path().join("outside");
    fs::create_dir_all(root.join(FORMAT_DIR).join("pages")).unwrap();
    fs::create_dir_all(outside.join("snapshots")).unwrap();
    let mut remote = FolderRemote::new(&root);
    remote
        .put(
            &format!("{FORMAT_DIR}/{}", page(1)),
            b"ours",
            &Expect::Absent,
        )
        .unwrap();
    write_atomic(&outside.join("file.wa"), b"outside").unwrap();
    write_atomic(&outside.join("snapshots/s.wa"), b"outside").unwrap();
    symlink(outside.join("file.wa"), root.join(FORMAT_DIR).join(page(2))).unwrap();
    symlink(
        outside.join("snapshots"),
        root.join(FORMAT_DIR).join("snapshots"),
    )
    .unwrap();
    (dir, root)
}

fn listed(root: &Path) -> Vec<String> {
    let mut remote = FolderRemote::new(root);
    let mut paths: Vec<String> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
    paths.sort();
    paths
}

#[test]
fn links_to_files_or_folders_outside_are_not_listed() {
    let (_dir, root) = planted();
    assert_eq!(listed(&root), [format!("{FORMAT_DIR}/{}", page(1))]);
}

#[test]
fn links_outside_are_never_read_or_written_through() {
    let (dir, root) = planted();
    let mut remote = FolderRemote::new(&root);
    let linked = format!("{FORMAT_DIR}/{}", page(2));
    let inside = format!("{FORMAT_DIR}/snapshots/s.wa");
    assert!(matches!(remote.get(&linked), Err(SyncError::Protocol(_))));
    assert!(matches!(remote.get(&inside), Err(SyncError::Protocol(_))));
    let put = remote.put(&linked, b"changed", &Expect::Rev("x".to_owned()));
    assert!(put.is_err(), "{put:?}");
    assert_eq!(
        fs::read(dir.path().join("outside/file.wa")).unwrap(),
        b"outside"
    );
}
