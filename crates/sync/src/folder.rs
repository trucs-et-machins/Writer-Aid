//! A remote that is a plain folder, such as one kept in sync by Syncthing or Dropbox desktop.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{plain_name, remove_optional, write_existing, write_new};

use crate::encode::content_hash;
use crate::error::{RemoteError, SyncError};
use crate::layout;
<<<<<<< HEAD
use crate::local::blob_cache::{BlobCache, DAY_NS, now_ns};
=======
use crate::local::blob_cache::{BlobCache, now_ns};
>>>>>>> origin/main
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR};

/// How long a listing may reuse the hash of a blob: a day.
const BLOB_HASH_AGE_NS: i64 = 24 * 3_600 * 1_000_000_000;

/// A [`Remote`] in a local folder. Revisions are SHA-256 content hashes.
///
/// Lists only the format folder ([`FORMAT_DIR`]) and its layout folders, skipping hidden
/// files such as sync-tool temporaries; files it cannot read are listed as unreadable.
/// Headers of other formats are only looked for, never read, and listed as unreadable;
/// nothing else of the root or of other formats' folders is opened, and no link is followed:
/// a linked format folder is refused with [`SyncError::Protocol`], changing nothing.
/// Checks of `Expect` cannot be atomic against an outside tool.
/// The root must exist and is never created: without it every call is
/// [`SyncError::Vanished`], since it may be an unplugged drive.
///
/// A listing reuses the hash of an image blob whose file is unchanged since an earlier one
<<<<<<< HEAD
/// (see `local::blob_cache`), for at most a day. The hashes live in this
=======
/// (see `local::blob_cache`; never on Windows), for at most a day. The hashes live in this
>>>>>>> origin/main
/// value only, and `get`, `put` and `delete` never use them.
#[derive(Debug, Clone)]
pub struct FolderRemote {
    root: PathBuf,
    /// The blobs the last listing saw, by place path.
    blobs: BlobCache,
}

impl FolderRemote {
    /// Uses the existing folder `root` as the vault folder.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            blobs: BlobCache::default(),
        }
    }

    /// Lists the place when the clock says `now`; also how many blob files were read.
    fn list_at(&mut self, now: Option<i64>) -> Result<(Vec<RemoteEntry>, usize), SyncError> {
        self.present()?;
<<<<<<< HEAD
        self.blobs.forget_older(now, DAY_NS);
=======
        self.blobs.forget_older(now, BLOB_HASH_AGE_NS);
>>>>>>> origin/main
        let mut found = Found::new(&self.blobs, now);
        let prefix = format!("{FORMAT_DIR}/");
        let folder = self.root.join(FORMAT_DIR);
        collect(&folder, &prefix, &mut found)?;
        for dir in layout::DIRS {
            collect(&folder.join(dir), &format!("{prefix}{dir}/"), &mut found)?;
        }
        generations(&self.root.join(FORMAT3_DIR), &mut found)?;
        other_formats(&self.root, &mut found.entries)?;
        let (entries, reads) = (found.entries, found.blob_reads);
        self.blobs = BlobCache::of(found.blobs);
        Ok((entries, reads))
    }

    /// Fails when the root folder is missing, or when the format folder is a link.
    fn present(&self) -> Result<(), SyncError> {
        match fs::metadata(&self.root) {
            Ok(meta) if meta.is_dir() => {
                for dir in [FORMAT_DIR, FORMAT3_DIR] {
                    let linked = fs::symlink_metadata(self.root.join(dir))
                        .is_ok_and(|link| link.is_symlink());
                    if linked {
                        return Err(SyncError::Protocol(format!(
                            "{dir} is a link, which is not followed"
                        )));
                    }
                }
                Ok(())
            },
            Ok(_) => Err(SyncError::Vanished),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Err(SyncError::Vanished),
            Err(err) => Err(SyncError::io(&self.root, err)),
        }
    }

    /// The file for a vault path; refuses paths that could leave the folder.
    fn file(&self, path: &str) -> Result<PathBuf, SyncError> {
        self.present()?;
        let safe = path.split('/').all(plain_name);
        if !safe {
            return Err(SyncError::Protocol(format!("invalid path {path:?}")));
        }
        let file = layout::local_file(&self.root, path);
        if path
            .split('/')
            .scan(self.root.clone(), |here, part| {
                here.push(part);
                Some(here.clone())
            })
            .any(|here| crate::local::is_link(&here))
        {
            return Err(SyncError::Protocol(
                "a symbolic link is not followed".to_owned(),
            ));
        }
        Ok(file)
    }
}

/// Creates the folders between `root` and `file`, but never `root` itself.
fn make_parent(root: &Path, file: &Path) -> Result<(), SyncError> {
    let Some(inside) = file
        .parent()
        .and_then(|parent| parent.strip_prefix(root).ok())
    else {
        return Ok(());
    };
    let mut folder = root.to_path_buf();
    for part in inside.components() {
        folder.push(part);
        match fs::DirBuilder::new().create(&folder) {
            Err(err) if err.kind() != io::ErrorKind::AlreadyExists => {
                return Err(SyncError::io(&folder, err));
            },
            Ok(()) | Err(_) => {},
        }
    }
    Ok(())
}

use listing::{Found, collect, generations, other_formats};

impl Remote for FolderRemote {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.list_at(now_ns()).map(|(entries, _reads)| entries)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        let file = self.file(path)?;
        let bytes = layout::read_checked(&file, path)?.ok_or_else(|| SyncError::not_found(path))?;
        let rev = content_hash(&bytes);
        Ok((bytes, rev))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let file = self.file(path)?;
        let current = layout::read_checked(&file, path)?.map(|old| content_hash(&old));
        let holds = match expect {
            Expect::Absent => current.is_none(),
            Expect::Rev(rev) => current.as_ref() == Some(rev),
        };
        if !holds {
            return Err(SyncError::conflict(path));
        }
        make_parent(&self.root, &file)?;
        let written = match expect {
            Expect::Absent => write_new(&file, bytes),
            Expect::Rev(_) => write_existing(&file, bytes),
        };
        match written {
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                Err(SyncError::conflict(path))
            },
            Err(err) => Err(SyncError::io(&file, err)),
            Ok(()) => Ok(content_hash(bytes)),
        }
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let file = self.file(path)?;
        match layout::read_checked(&file, path)? {
            None => Err(SyncError::not_found(path)),
            Some(old) if content_hash(&old) != rev => Err(SyncError::conflict(path)),
            Some(_) => remove_optional(&file).map_err(|err| SyncError::io(&file, err)),
        }
    }
}

#[cfg(test)]
<<<<<<< HEAD
=======
#[cfg(unix)]
>>>>>>> origin/main
mod blob_hash_tests;
#[cfg(test)]
mod blob_tests;
#[cfg(test)]
#[cfg(unix)]
mod link_tests;
mod listing;
#[cfg(test)]
mod tests;
