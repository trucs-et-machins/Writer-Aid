//! Which blobs a listing reads again: an unchanged one once a day, a changed one at once.
//! `get`, `put` and `delete` never trust a kept hash.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use wa_vault::fsx::write_atomic;

use crate::encode::content_hash;
use crate::local::blob_cache::now_ns;
use crate::testkit::page;
use crate::{Expect, FolderRemote, Remote as _, SyncError};

const BLOB: &str = "v2/blobs/0123456789abcdefghjkmnpqrs.wa";
const HOUR_NS: i64 = 3_600_000_000_000;

/// A place holding `BLOB` with `bytes`, already listed once: its hash is kept.
fn listed_place(bytes: &[u8]) -> (tempfile::TempDir, PathBuf, FolderRemote) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(BLOB);
    write_atomic(&file, bytes).unwrap();
    std::thread::sleep(Duration::from_millis(2100));
    let mut remote = FolderRemote::new(dir.path());
    assert_eq!(rev_and_reads(&mut remote).1, 1, "a new remote reads it");
    assert_eq!(rev_and_reads(&mut remote).1, 0, "and only once");
    (dir, file, remote)
}

/// The revision a listing gives the blob, and how many blobs it read.
fn rev_and_reads(remote: &mut FolderRemote) -> (Option<String>, usize) {
    let (entries, reads) = remote.list_at(now_ns()).unwrap();
    let blob = entries.into_iter().find(|entry| entry.path == BLOB);
    (blob.map(|entry| entry.rev), reads)
}

<<<<<<< HEAD
/// Overwrites `file` in place, keeping its file id.
=======
/// Overwrites `file` in place, keeping its inode.
>>>>>>> origin/main
fn overwrite(file: &Path, bytes: &[u8]) {
    let mut open = File::options().write(true).open(file).unwrap();
    open.write_all(bytes).unwrap();
}

fn assert_seen(remote: &mut FolderRemote, bytes: &[u8]) {
    let (rev, reads) = rev_and_reads(remote);
    assert_eq!(rev, Some(content_hash(bytes)), "the bytes there now");
    assert_eq!(reads, 1, "read again");
}

#[test]
fn an_unchanged_blob_keeps_its_entry_and_a_page_is_always_read() {
    let (dir, _file, mut remote) = listed_place(b"picture");
    write_atomic(&dir.path().join("v2").join(page(1)), b"page").unwrap();
    let first = remote.list().unwrap();
    assert_eq!(remote.list().unwrap(), first, "path, revision and size");
    let mut opened = FolderRemote::new(dir.path());
    assert_eq!(opened.list().unwrap(), first, "as a new remote lists it");
}

#[test]
fn a_same_length_rewrite_in_place_is_found() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    overwrite(&file, b"damaged");
    assert_seen(&mut remote, b"damaged");
}

<<<<<<< HEAD
/// Overwrites `file` in place and sets its old modification time back.
fn overwrite_unseen(file: &Path, bytes: &[u8]) {
    let before = fs::metadata(file).unwrap().modified().unwrap();
    overwrite(file, bytes);
    let open = File::options().write(true).open(file).unwrap();
    open.set_modified(before).unwrap();
    assert_eq!(fs::metadata(file).unwrap().modified().unwrap(), before);
}

#[test]
#[cfg(unix)]
fn a_rewrite_with_its_mtime_set_back_is_found() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    overwrite_unseen(&file, b"damaged");
    assert_seen(&mut remote, b"damaged");
}

/// The one change Windows cannot show (ADR 0032): found by the full checks.
#[test]
fn a_rewrite_with_its_mtime_set_back_is_found_by_a_new_remote_and_after_a_day() {
    let (dir, file, mut remote) = listed_place(b"picture");
    overwrite_unseen(&file, b"damaged");
    assert_eq!(remote.get(BLOB).unwrap().0, b"damaged", "the real bytes");
    assert_seen(&mut FolderRemote::new(dir.path()), b"damaged");
    let tomorrow = now_ns().map(|now| now + 25 * HOUR_NS);
    let (entries, _reads) = remote.list_at(tomorrow).unwrap();
    let blob = entries.into_iter().find(|entry| entry.path == BLOB);
    assert_eq!(blob.unwrap().rev, content_hash(b"damaged"), "after a day");
}

=======
#[test]
fn a_rewrite_with_its_mtime_set_back_is_found() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    let before = fs::metadata(&file).unwrap().modified().unwrap();
    overwrite(&file, b"damaged");
    let open = File::options().write(true).open(&file).unwrap();
    open.set_modified(before).unwrap();
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), before);
    assert_seen(&mut remote, b"damaged");
}

>>>>>>> origin/main
#[test]
fn a_file_renamed_over_it_is_found_even_with_the_same_mtime() {
    let (dir, file, mut remote) = listed_place(b"picture");
    let other = dir.path().join("other");
    write_atomic(&other, b"another").unwrap();
    let mtime: SystemTime = fs::metadata(&file).unwrap().modified().unwrap();
    let open = File::options().write(true).open(&other).unwrap();
    open.set_modified(mtime).unwrap();
    fs::rename(&other, &file).unwrap();
    assert_seen(&mut remote, b"another");
}

#[test]
fn a_truncated_blob_is_found() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    let open = File::options().write(true).open(&file).unwrap();
    open.set_len(3).unwrap();
    assert_seen(&mut remote, b"pic");
}

#[test]
fn a_blob_that_is_gone_is_not_listed_and_its_hash_is_dropped() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    fs::remove_file(&file).unwrap();
    assert_eq!(rev_and_reads(&mut remote), (None, 0));
    assert!(remote.blobs.blobs.is_empty(), "nothing kept for it");
}

#[test]
fn an_unchanged_blob_is_read_again_after_a_day() {
    let (_dir, _file, mut remote) = listed_place(b"picture");
    let later = |hours: i64| now_ns().map(|now| now + hours * HOUR_NS);
    assert_eq!(remote.list_at(later(23)).unwrap().1, 0, "not within a day");
    assert_eq!(remote.list_at(later(25)).unwrap().1, 1, "after a day");
}

#[test]
fn get_put_and_delete_use_the_real_bytes_and_not_the_kept_hash() {
    let (_dir, file, mut remote) = listed_place(b"picture");
    let kept = remote.blobs.get(BLOB).unwrap().hash.clone();
    overwrite(&file, b"damaged");
    let (bytes, rev) = remote.get(BLOB).unwrap();
    assert_eq!(
        (bytes, rev),
        (b"damaged".to_vec(), content_hash(b"damaged"))
    );
    let put = remote.put(BLOB, b"new", &Expect::Rev(kept.clone()));
    assert!(matches!(put, Err(SyncError::Conflict(_))), "{put:?}");
    let deleted = remote.delete(BLOB, &kept);
    assert!(matches!(deleted, Err(SyncError::Conflict(_))));
    assert_eq!(fs::read(&file).unwrap(), b"damaged", "left as it is");
}
