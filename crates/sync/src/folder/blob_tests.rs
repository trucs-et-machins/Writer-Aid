//! The folder remote refuses a blob longer than the largest envelope, before reading it:
//! in a get, a put, a delete and a listing.

use std::fs::{self, File};
use std::path::Path;

use super::listing::{Found, collect};
use crate::error::SyncError;
use crate::local::blob_cache::BlobCache;
use crate::{Expect, FolderRemote, Remote as _};

const ID: &str = "0123456789abcdefghjkmnpqrs";

/// A blob file of the largest length plus one, sparse: nothing real is written.
fn oversized(file: &Path) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let long = File::create(file).unwrap();
    long.set_len(crate::layout::blob_limit() + 1).unwrap();
}

/// Whether `result` is the per-file refusal of the blob at `path`.
fn refused<T>(result: Result<T, SyncError>, path: &str) -> bool {
    result.err().is_some_and(|err| {
        let said = err.to_string();
        said.starts_with("remote file cannot be downloaded") && said.contains(path)
    })
}

#[test]
fn a_blob_longer_than_the_largest_envelope_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    let path = format!("blobs/{ID}.wa");
    oversized(&root.join(&path));
    let mut remote = FolderRemote::new(&root);
    assert!(refused(remote.get(&path), &path), "get refused");
}

#[test]
fn a_put_over_an_oversized_blob_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    let path = format!("blobs/{ID}.wa");
    oversized(&root.join(&path));
    let mut remote = FolderRemote::new(&root);
    let put = remote.put(&path, b"new", &Expect::Absent);
    assert!(refused(put, &path), "put refused");
}

#[test]
fn a_delete_of_an_oversized_blob_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("vault");
    let path = format!("blobs/{ID}.wa");
    oversized(&root.join(&path));
    let mut remote = FolderRemote::new(&root);
    assert!(
        refused(remote.delete(&path, "rev"), &path),
        "delete refused"
    );
}

#[test]
fn a_listing_names_an_oversized_blob_and_lists_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("blobs");
    let long = format!("{ID}.wa");
    oversized(&folder.join(&long));
    wa_vault::fsx::write_atomic(&folder.join("0123456789abcdefghjkmnpqrt.wa"), b"small").unwrap();
    let known = BlobCache::default();
    let mut out = Found::new(&known, None);
    collect(&folder, "v2/blobs/", &mut out).unwrap();
    let flagged = |name: &str| {
        out.entries
            .iter()
            .find(|entry| entry.path == format!("v2/blobs/{name}"))
            .map(|entry| entry.unreadable)
    };
    assert_eq!(flagged(&long), Some(true), "named unreadable");
    assert_eq!(
        flagged("0123456789abcdefghjkmnpqrt.wa"),
        Some(false),
        "rest listed"
    );
}
