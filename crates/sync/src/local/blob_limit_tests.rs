//! The exact limits of reusing a blob's hash and of a blob's length, and blobs that are
//! missing or cannot be looked at.

use std::fs::{self, File};
use std::path::Path;

use wa_vault::fsx::write_atomic;

use super::blob_cache::{BlobCache, DAY_NS, Stamp, hash_at, now_ns};
use super::scan_paths;

const BLOB: &str = "blobs/0123456789abcdefghjkmnpqrs.wa";
const MARGIN_NS: i64 = 2_000_000_000;

/// A cache with the hash of the blob under `root`, taken `gap` after its last change; also
/// when that was.
fn hashed_after(root: &Path, gap: i64) -> (BlobCache, i64) {
    let file = root.join(BLOB);
    let first = hash_at(&file, BLOB, &BlobCache::default(), now_ns()).unwrap();
    let stamp = first.unwrap().stamp.unwrap();
    let hashed_at_ns = stamp.fingerprint.changed_ns() + gap;
    let stamp = Stamp {
        hashed_at_ns,
        ..stamp
    };
    let cache = BlobCache::of([(BLOB.to_owned(), stamp)].into());
    (cache, hashed_at_ns)
}

#[test]
fn a_hash_is_reused_only_past_the_margin_and_never_before_it_was_taken() {
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join(BLOB), b"one").unwrap();
    for (gap, later, read) in [
        (MARGIN_NS, 0, true),
        (MARGIN_NS + 1, 0, false),
        (MARGIN_NS + 1, -1, true),
        (MARGIN_NS + 1, DAY_NS - 1, false),
        (MARGIN_NS + 1, DAY_NS, cfg!(windows)),
    ] {
        let (cache, taken) = hashed_after(dir.path(), gap);
        let file = dir.path().join(BLOB);
        let hashed = hash_at(&file, BLOB, &cache, Some(taken + later)).unwrap();
        assert_eq!(hashed.unwrap().read, read, "{gap} ns, then {later} ns");
    }
}

#[test]
fn a_kept_hash_is_forgotten_once_it_is_exactly_a_day_old() {
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join(BLOB), b"one").unwrap();
    let (mut cache, taken) = hashed_after(dir.path(), MARGIN_NS + 1);
    cache.forget_older(Some(taken + DAY_NS - 1), DAY_NS);
    assert!(cache.get(BLOB).is_some(), "a nanosecond short of a day");
    cache.forget_older(Some(taken + DAY_NS), DAY_NS);
    assert!(cache.get(BLOB).is_none(), "a day");
}

#[test]
fn a_blob_of_exactly_the_largest_length_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(BLOB);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let largest = crate::layout::blob_limit();
    File::create(&file).unwrap().set_len(largest).unwrap();
    let bytes = super::read(dir.path(), BLOB).unwrap().unwrap();
    assert_eq!(u64::try_from(bytes.len()).unwrap(), largest, "all of it");
}

#[test]
fn a_missing_blob_is_missing_and_nothing_failed() {
    let dir = tempfile::tempdir().unwrap();
    let gone = scan_paths(dir.path(), &[BLOB.to_owned()], &BlobCache::default());
    assert!(gone.hashes.is_empty(), "nothing to hash");
    assert!(gone.failed.is_empty(), "and nothing wrong");
}

/// Windows tells a file in the place of the folder as "not found".
#[cfg(unix)]
#[test]
fn a_blob_that_cannot_be_looked_at_is_failed_and_never_missing() {
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join("blobs"), b"a file, not a folder").unwrap();
    let scanned = scan_paths(dir.path(), &[BLOB.to_owned()], &BlobCache::default());
    assert_eq!(scanned.failed, [BLOB]);
}
