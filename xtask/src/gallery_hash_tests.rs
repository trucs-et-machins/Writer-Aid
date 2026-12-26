//! Tests of the content hash behind `cargo xtask gallery --check`.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use super::gallery_hash::hash_files;

fn put(path: &std::path::Path, text: &str) {
    crate::util::write_atomic(path, text.as_bytes()).unwrap();
}

fn scratch(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("xtask-gallery-hash-{}-{name}", std::process::id()));
    let _stale: std::io::Result<()> = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_changed_byte_changes_the_hash_and_equal_bytes_with_a_newer_date_do_not() {
    let dir = scratch("bytes");
    let files = vec!["a.txt".to_owned(), "sub/b.txt".to_owned()];
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    put(&dir.join("a.txt"), "x");
    put(&dir.join("sub/b.txt"), "y");
    let first = hash_files(&dir, &files).unwrap();

    put(&dir.join("a.txt"), "z");
    assert_ne!(hash_files(&dir, &files).unwrap(), first, "one byte changed");

    put(&dir.join("a.txt"), "x");
    let later = SystemTime::now() + Duration::from_hours(90 * 24);
    std::fs::File::options()
        .write(true)
        .open(dir.join("a.txt"))
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert_eq!(
        hash_files(&dir, &files).unwrap(),
        first,
        "same bytes, newer date"
    );
    let _stale: std::io::Result<()> = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_renamed_file_changes_the_hash_and_a_deleted_one_counts_as_changed() {
    let dir = scratch("names");
    put(&dir.join("a.txt"), "x");
    let first = hash_files(&dir, &["a.txt".to_owned()]).unwrap();
    assert_ne!(
        hash_files(&dir, &["b.txt".to_owned()]).unwrap(),
        first,
        "other path"
    );
    std::fs::remove_file(dir.join("a.txt")).unwrap();
    assert_ne!(
        hash_files(&dir, &["a.txt".to_owned()]).unwrap(),
        first,
        "deleted"
    );
    let _stale: std::io::Result<()> = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_order_of_the_file_list_does_not_matter() {
    let dir = scratch("order");
    put(&dir.join("a.txt"), "x");
    put(&dir.join("b.txt"), "y");
    let forward = hash_files(&dir, &["a.txt".to_owned(), "b.txt".to_owned()]).unwrap();
    let backward = hash_files(&dir, &["b.txt".to_owned(), "a.txt".to_owned()]).unwrap();
    assert_eq!(forward, backward, "sorted paths");
    let _stale: std::io::Result<()> = std::fs::remove_dir_all(&dir);
}
