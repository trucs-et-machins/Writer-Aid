//! The device's working copy: finding, hashing, reading and replacing synced files.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use wa_vault::fsx::{read_optional, write_atomic};

use self::blob_cache::{BlobCache, Stamp};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;

pub(crate) mod blob_cache;
#[cfg(test)]
mod blob_limit_tests;
#[cfg(test)]
mod blob_tests;
mod fingerprint;

/// What a scan of the working copy found.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    /// Content hashes of every readable synced file, by vault path.
    pub(crate) hashes: BTreeMap<String, String>,
    /// Synced files that could not be read, by vault path.
    pub(crate) failed: Vec<String>,
    /// The stamps of every blob this scan saw; they replace the saved cache.
    pub(crate) blobs: BTreeMap<String, Stamp>,
    /// How many blob files were read, not taken from the cache.
    pub(crate) blob_reads: usize,
}

impl Scan {
    /// Hashes one synced file: a blob through the cache, anything else by reading it.
    fn take(&mut self, root: &Path, path: String, cache: &BlobCache) {
        let file = layout::local_file(root, &path);
        if !layout::is_blob(&path) {
            match read_optional(&file) {
                Ok(Some(bytes)) => {
                    self.hashes.insert(path, content_hash(&bytes));
                },
                Ok(None) => {},
                Err(_) => self.failed.push(path),
            }
            return;
        }
        match blob_cache::hash(&file, &path, cache) {
            Ok(Some(hashed)) => {
                self.blob_reads += usize::from(hashed.read);
                if let Some(stamp) = hashed.stamp {
                    self.blobs.insert(path.clone(), stamp);
                }
                self.hashes.insert(path, hashed.hash);
            },
            Ok(None) => {},
            Err(_) => self.failed.push(path),
        }
    }
}

/// Hashes every synced file under `root`. A file that cannot be read is listed in
/// `failed`, except `vault.json`, which stops the scan. Symbolic links are never followed.
/// Blobs are hashed through `cache`.
pub(crate) fn scan(root: &Path, cache: &BlobCache) -> Result<Scan, SyncError> {
    let mut found = Scan::default();
    if is_link(&root.join(layout::HEADER)) {
        found.failed.push(layout::HEADER.to_owned());
    } else if let Some(bytes) = read(root, layout::HEADER)? {
        found
            .hashes
            .insert(layout::HEADER.to_owned(), content_hash(&bytes));
    }
    for dir in layout::DIRS {
        let folder = root.join(dir);
        if is_link(&folder) {
            continue;
        }
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(SyncError::io(&folder, err)),
        };
        for entry in entries {
            let entry = entry.map_err(|err| SyncError::io(&folder, err))?;
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            let path = format!("{dir}/{name}");
            let is_dir = entry.file_type().map(|kind| kind.is_dir());
            let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            if !layout::is_synced(&path) || matches!(is_dir, Ok(true)) || is_link {
                continue;
            }
            if is_dir.is_err() {
                found.failed.push(path);
            } else {
                found.take(root, path, cache);
            }
        }
    }
    Ok(found)
}

/// The vault paths of the image blobs under `root`, none of them opened. Empty when the
/// folder is missing, is a link or cannot be listed.
pub(crate) fn blob_paths(root: &Path) -> Vec<String> {
    let folder = root.join(layout::BLOB_DIR);
    if is_link(&folder) {
        return Vec::new();
    }
    let entries = fs::read_dir(&folder).into_iter().flatten().flatten();
    entries
        .filter(|entry| {
            entry
                .file_type()
                .is_ok_and(|kind| !kind.is_dir() && !kind.is_symlink())
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .map(|name| format!("{}/{name}", layout::BLOB_DIR))
        .filter(|path| layout::is_blob(path))
        .collect()
}

/// Hashes the synced files at `paths` under `root`, as [`scan`] does for the folders.
#[cfg(test)]
pub(crate) fn scan_paths(root: &Path, paths: &[String], cache: &BlobCache) -> Scan {
    let mut found = Scan::default();
    for path in paths {
        found.take(root, path.clone(), cache);
    }
    found
}

/// Whether `path` is a symbolic link, which is never followed.
pub(crate) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// Reads a synced file; `None` when it does not exist.
pub(crate) fn read(root: &Path, path: &str) -> Result<Option<Vec<u8>>, SyncError> {
    let file = layout::local_file(root, path);
    layout::read_checked(&file, path)
}

/// Replaces a synced file atomically.
pub(crate) fn write(root: &Path, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
    let file = layout::local_file(root, path);
    write_atomic(&file, bytes).map_err(|err| SyncError::io(&file, err))
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn a_link_to_a_file_outside_is_not_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("vault");
        let outside = dir.path().join("outside.wa");
        wa_vault::fsx::write_atomic(&outside, b"outside").unwrap();
        fs::create_dir_all(root.join("pages")).unwrap();
        let link = "pages/0123456789abcdefghjkmnpqrs.wa";
        symlink(&outside, root.join(link)).unwrap();
        let scan = super::scan(&root, &super::blob_cache::BlobCache::default()).unwrap();
        assert!(scan.hashes.is_empty(), "link not hashed");
        assert!(scan.failed.is_empty(), "link not failed");
    }

    #[test]
    fn a_linked_layout_folder_and_a_linked_header_are_not_scanned() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("vault");
        let outside = dir.path().join("outside");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(outside.join("pages")).unwrap();
        wa_vault::fsx::write_atomic(&outside.join("pages/0123456789abcdefghjkmnpqrs.wa"), b"x")
            .unwrap();
        wa_vault::fsx::write_atomic(&outside.join("header.json"), b"header").unwrap();
        symlink(outside.join("pages"), root.join("pages")).unwrap();
        symlink(outside.join("header.json"), root.join("vault.json")).unwrap();
        let scan = super::scan(&root, &super::blob_cache::BlobCache::default()).unwrap();
        assert!(scan.hashes.is_empty(), "nothing through a link is hashed");
        assert_eq!(
            scan.failed,
            ["vault.json"],
            "a linked header is named as failed"
        );
    }
}
