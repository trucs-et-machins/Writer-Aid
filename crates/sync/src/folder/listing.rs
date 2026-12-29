//! Listing a folder place: this format's files, every key generation in `v3/`, and the
//! headers of other formats, looked for and never read.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::local::blob_cache::{self, BlobCache, Stamp};
use crate::remote::RemoteEntry;
use crate::versioned::{FORMAT3_DIR, other_folder};

/// What one listing found, and the blob hashes it may reuse.
#[derive(Debug)]
pub(super) struct Found<'a> {
    /// Every file listed so far.
    pub(super) entries: Vec<RemoteEntry>,
    /// The stamps of every blob seen; they replace `known`, so a file that is gone is dropped.
    pub(super) blobs: BTreeMap<String, Stamp>,
    /// How many blob files were read.
    pub(super) blob_reads: usize,
    known: &'a BlobCache,
    now: Option<i64>,
}

impl<'a> Found<'a> {
    /// Nothing yet; blobs are hashed through `known` when the clock says `now`.
    pub(super) const fn new(known: &'a BlobCache, now: Option<i64>) -> Self {
        Self {
            entries: Vec::new(),
            blobs: BTreeMap::new(),
            blob_reads: 0,
            known,
            now,
        }
    }

    /// Lists the file at `path`: one that cannot be read as unreadable, a missing one not.
    fn take(&mut self, file: &Path, path: String) {
        let hashed = if layout::is_blob(&path) {
            self.blob(file, &path)
        } else {
            layout::read_checked(file, &path).map(|read| {
                read.map(|bytes| {
                    let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
                    (content_hash(&bytes), size)
                })
            })
        };
        match hashed {
            Ok(Some((rev, size))) => self.entries.push(RemoteEntry {
                path,
                rev,
                size,
                unreadable: false,
            }),
            Ok(None) => {},
            Err(_) => self.entries.push(RemoteEntry::unreadable(path)),
        }
    }

    /// The hash and size of a blob, read only when its file may have changed.
    fn blob(&mut self, file: &Path, path: &str) -> Result<Option<(String, u64)>, SyncError> {
        let Some(hashed) = blob_cache::hash_at(file, path, self.known, self.now)? else {
            return Ok(None);
        };
        self.blob_reads += usize::from(hashed.read);
        if let Some(stamp) = hashed.stamp {
            self.blobs.insert(path.to_owned(), stamp);
        }
        Ok(Some((hashed.hash, hashed.len)))
    }
}

/// Lists the files of `folder`. One that cannot be read is listed as unreadable; a symbolic
/// link, or a `folder` that is one, is skipped.
pub(super) fn collect(folder: &Path, prefix: &str, out: &mut Found<'_>) -> Result<(), SyncError> {
    if crate::local::is_link(folder) {
        return Ok(());
    }
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_dir = entry.file_type().map(|kind| kind.is_dir());
        let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
        if name.starts_with('.') || matches!(is_dir, Ok(true)) || is_link {
            continue;
        }
        let path = format!("{prefix}{name}");
        if is_dir.is_err() {
            out.entries.push(RemoteEntry::unreadable(path));
        } else {
            out.take(&entry.path(), path);
        }
    }
    Ok(())
}

/// Whether `file` may be a file, without following a link to one. Only a missing file
/// or another kind of entry rules it out: one that cannot be looked at may be there.
fn plain_file(file: &Path) -> bool {
    match fs::symlink_metadata(file) {
        Ok(meta) => meta.is_file(),
        Err(err) => !matches!(
            err.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ),
    }
}

/// Format 3: `v3/vault.json`, and of every key generation in `v3/` its `vault.json` and
/// layout folders.
pub(super) fn generations(folder: &Path, out: &mut Found<'_>) -> Result<(), SyncError> {
    let prefix = format!("{FORMAT3_DIR}/");
    collect(folder, &prefix, out)?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let real = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !real || !layout::is_generation(&name) {
            continue;
        }
        let header = entry.path().join(layout::HEADER);
        if plain_file(&header) {
            let path = format!("{prefix}{name}/{}", layout::HEADER);
            out.take(&header, path);
        }
        for dir in layout::DIRS {
            let inside = entry.path().join(dir);
            collect(&inside, &format!("{prefix}{name}/{dir}/"), out)?;
        }
    }
    Ok(())
}

/// The headers of other formats: `vault.json` at the root, and in other formats' folders
/// (`v1/`, `v3/`…). Looked for, never read; links are not followed.
pub(super) fn other_formats(root: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    if plain_file(&root.join(layout::HEADER)) {
        out.push(RemoteEntry::unreadable(layout::HEADER.to_owned()));
    }
    let entries = fs::read_dir(root).map_err(|err| SyncError::io(root, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(root, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let listed = name.eq_ignore_ascii_case(FORMAT3_DIR);
        if folder
            && !listed
            && other_folder(&name)
            && plain_file(&entry.path().join(layout::HEADER))
        {
            out.push(RemoteEntry::unreadable(format!(
                "{name}/{}",
                layout::HEADER
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use wa_vault::fsx::write_atomic;

    use crate::Remote as _;
    use crate::folder::FolderRemote;
    use crate::testkit::page;

    #[test]
    fn lists_the_header_of_every_key_generation_in_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let generation = "0123456789abcdefghjkmnpqrs";
        let inside = dir.path().join("v3").join(generation);
        write_atomic(&dir.path().join("v3/vault.json"), b"stub").unwrap();
        write_atomic(&inside.join("vault.json"), b"later").unwrap();
        write_atomic(&inside.join(page(1)), b"page").unwrap();
        write_atomic(&dir.path().join("v3/not-an-id/vault.json"), b"no").unwrap();
        let mut remote = FolderRemote::new(dir.path());
        let paths: BTreeSet<_> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
        let page = format!("v3/{generation}/{}", page(1));
        let want = [
            "v3/vault.json",
            &page,
            &format!("v3/{generation}/vault.json"),
        ];
        assert_eq!(
            paths,
            want.map(str::to_owned).into(),
            "never another folder"
        );
    }

    #[test]
    fn a_folder_that_cannot_be_listed_is_an_error_never_an_empty_one() {
        for (folder, name) in [("v2", "v2"), ("v2/pages", "pages"), ("v3", "v3")] {
            let dir = tempfile::tempdir().unwrap();
            write_atomic(&dir.path().join(folder), b"a file, not a folder").unwrap();
            let refused = FolderRemote::new(dir.path()).list().unwrap_err();
            assert_eq!(refused.to_string(), format!("cannot access {name}"));
        }
    }
}
