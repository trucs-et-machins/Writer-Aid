//! The blob hash cache: what is read again, and what an older state file looks like.

use std::fs::File;
use std::path::Path;

use wa_vault::fsx::write_atomic;

use super::blob_cache::{self, BlobCache};
use super::scan_paths;
use crate::SyncState;
use crate::state::Base;

const ID: &str = "0123456789abcdefghjkmnpqrs";

fn blob() -> String {
    format!("blobs/{ID}.wa")
}

fn write(root: &Path, bytes: &[u8]) {
    write_atomic(&root.join(blob()), bytes).unwrap();
}

/// Makes the blob look written an hour ago, so its hash may be reused.
fn age(root: &Path) {
    use std::time::{Duration, SystemTime};

    let when = SystemTime::now() - Duration::from_secs(3600);
    let file = File::options().write(true).open(root.join(blob())).unwrap();
    file.set_modified(when).unwrap();
}

fn scan(root: &Path, cache: &BlobCache) -> super::Scan {
    scan_paths(root, &[blob()], cache)
}

/// Waits until the hash margin (2 s) after the blob's last change has passed.
fn let_margin_pass() {
    std::thread::sleep(std::time::Duration::from_millis(2100));
}

#[test]
fn an_unchanged_blob_is_not_read_again() {
    use crate::encode::content_hash;
    use std::collections::BTreeMap;

    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    let_margin_pass();
    let first = scan(dir.path(), &BlobCache::of(BTreeMap::new()));
    assert_eq!(first.blob_reads, 1, "the first round reads it");
    let cache = BlobCache::of(first.blobs);
    let second = scan(dir.path(), &cache);
    assert_eq!(second.blob_reads, 0, "the unchanged blob is not read");
    assert_eq!(second.hashes[&blob()], content_hash(b"one"), "same hash");
}

#[test]
fn a_blob_replaced_by_one_of_the_same_length_is_seen() {
    use crate::encode::content_hash;

    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    age(dir.path());
    let cache = BlobCache::of(scan(dir.path(), &BlobCache::default()).blobs);
    write(dir.path(), b"two");
    age(dir.path());
    let after = scan(dir.path(), &cache);
    assert_eq!(after.blob_reads, 1, "the replaced blob is read");
    assert_eq!(after.hashes[&blob()], content_hash(b"two"), "new content");
}

#[test]
fn an_mtime_set_back_alone_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    age(dir.path());
    let first = scan(dir.path(), &BlobCache::default());
    let second = scan(dir.path(), &BlobCache::of(first.blobs));
    assert_eq!(
        second.blob_reads, 1,
        "the change (Windows: creation) time is recent: read again"
    );
}

/// How many reads a round `hours` from now needs for a blob hashed today.
fn reads_after(hours: i64) -> usize {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    let_margin_pass();
    let cache = BlobCache::of(scan(dir.path(), &BlobCache::default()).blobs);
    let later = blob_cache::now_ns().map(|now| now + hours * 3_600_000_000_000);
    let file = dir.path().join(blob());
    let hashed = blob_cache::hash_at(&file, &blob(), &cache, later).unwrap();
    usize::from(hashed.unwrap().read)
}

#[test]
fn a_saved_hash_lasts_a_day_on_windows_and_longer_elsewhere() {
    assert_eq!(reads_after(23), 0, "not read within a day");
    assert_eq!(reads_after(25), usize::from(cfg!(windows)), "after a day");
}

#[test]
fn a_changed_ctime_alone_is_seen() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    let_margin_pass();
    let mut blobs = scan(dir.path(), &BlobCache::default()).blobs;
    blobs.get_mut(&blob()).unwrap().fingerprint.ctime_ns -= 1_000_000_000;
    let again = scan(dir.path(), &BlobCache::of(blobs));
    assert_eq!(again.blob_reads, 1, "a different ctime means a read");
}

#[test]
fn a_blob_longer_than_the_largest_envelope_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(blob());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let long = File::create(&path).unwrap();
    long.set_len(crate::layout::blob_limit() + 1).unwrap();
    let found = scan(dir.path(), &BlobCache::default());
    assert_eq!(found.failed, [blob()], "named failed");
    assert!(found.hashes.is_empty(), "nothing hashed");
    assert_eq!(found.blob_reads, 0, "nothing read");
}

#[test]
fn a_blob_written_within_the_margin_is_read_every_round() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    let first = scan(dir.path(), &BlobCache::default());
    let again = scan(dir.path(), &BlobCache::of(first.blobs));
    assert_eq!(again.blob_reads, 1, "a fresh file may still change unseen");
}

#[test]
fn a_hash_taken_in_the_future_is_taken_again() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), b"one");
    age(dir.path());
    let mut blobs = scan(dir.path(), &BlobCache::default()).blobs;
    let hour_ns = 3_600_000_000_000;
    blobs.get_mut(&blob()).unwrap().hashed_at_ns += hour_ns;
    let again = scan(dir.path(), &BlobCache::of(blobs));
    assert_eq!(again.blob_reads, 1, "the clock may have gone back");
}

#[test]
fn a_damaged_or_partial_cache_is_empty_and_the_blob_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cache.json");
    write(dir.path(), b"one");
    for bytes in [
        &b"{not json"[..],
        br#"{"version":1,"blobs":{"blobs/x.wa":{"hash":"h","hashed_at_ns":1}}}"#,
        br#"{"version":9,"blobs":{}}"#,
    ] {
        write_atomic(&file, bytes).unwrap();
        let loaded = BlobCache::load(&file);
        assert!(loaded.blobs.is_empty(), "unusable cache is empty");
        assert_eq!(scan(dir.path(), &loaded).blob_reads, 1, "so it is read");
    }
}

#[test]
fn the_cache_round_trips_through_its_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cache.json");
    write(dir.path(), b"one");
    let cache = BlobCache::of(scan(dir.path(), &BlobCache::default()).blobs);
    cache.save(&file).unwrap();
    assert_eq!(BlobCache::load(&file), cache, "saved and loaded alike");
}

#[test]
fn the_state_file_keeps_the_shape_older_builds_read() {
    let dir = tempfile::tempdir().unwrap();
    let state_file = dir.path().join("state.json");
    write(dir.path(), b"one");
    let mut state = SyncState::load(&state_file).unwrap();
    let base = Base {
        hash: "h".to_owned(),
        rev: "r".to_owned(),
    };
    state.set_base("vault.json", base).unwrap();
    let fresh = scan(dir.path(), state.blobs()).blobs;
    state.keep_blobs(fresh);
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&state_file).unwrap()).unwrap();
    let keys: Vec<&str> = saved
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["base", "version"], "no new key in state.json");
    let sidecar = crate::blob_cache_path(&state_file);
    assert!(sidecar.exists(), "the blob hashes live beside it");
    let reloaded = SyncState::load(&state_file).unwrap();
    assert!(reloaded.blobs().get(&blob()).is_some(), "kept across loads");
}

#[test]
fn a_state_file_from_an_older_build_loads_with_no_blob_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let state_file = dir.path().join("state.json");
    write_atomic(&state_file, br#"{"version":1,"base":{}}"#).unwrap();
    let state = SyncState::load(&state_file).unwrap();
    assert!(state.blobs().blobs.is_empty(), "nothing cached yet");
}

#[test]
fn a_local_read_of_an_oversized_blob_is_refused_before_it_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(blob());
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let long = File::create(&file).unwrap();
    long.set_len(crate::layout::blob_limit() + 1).unwrap();
    let read = crate::local::read(dir.path(), &blob());
    assert!(read.is_err(), "refused, not read");
}
