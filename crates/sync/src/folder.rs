//! A remote that is a plain folder, such as one kept in sync by Syncthing or Dropbox desktop.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_vault::fsx::{plain_name, read_optional, remove_optional, write_existing_if, write_new};

use crate::encode::content_hash;
use crate::error::{RemoteError, SyncError};
use crate::layout;
use crate::local::blob_cache::{BlobCache, DAY_NS, now_ns};
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR};

/// A [`Remote`] in a local folder. Revisions are SHA-256 content hashes.
///
/// Lists only the format folder ([`FORMAT_DIR`]) and its layout folders, skipping hidden
/// files such as sync-tool temporaries; files it cannot read are listed as unreadable.
/// Headers of other formats are only looked for, never read, and listed as unreadable;
/// nothing else of the root or of other formats' folders is opened, and no link is followed:
/// a linked format folder is refused with [`SyncError::Protocol`], changing nothing.
/// Checks of `Expect` cannot be atomic against an outside tool: a put looks again just before
/// its rename, and only that instant is left.
/// The root must exist and is never created: without it every call is
/// [`SyncError::Vanished`], since it may be an unplugged drive or a dead mount.
///
/// A listing reuses the hash of an image blob whose file is unchanged since an earlier one
/// (see `local::blob_cache`), for at most a day. The hashes live in this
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

    /// The place's folder.
    fn root(&self) -> &Path {
        &self.root
    }

    /// Lists the place when the clock says `now`; also how many blob files were read.
    fn list_at(&mut self, now: Option<i64>) -> Result<(Vec<RemoteEntry>, usize), SyncError> {
        self.present()?;
        self.blobs.forget_older(now, DAY_NS);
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
            Err(err) => Err(root_error(err)),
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

    /// [`Remote::put`]; `written` runs once a replacement is on disk, before the last look.
    fn put_watched(
        &self,
        path: &str,
        bytes: &[u8],
        expect: &Expect,
        mut written: impl FnMut(),
    ) -> Result<String, RemoteError> {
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
        let wrote = match expect {
            Expect::Absent => write_new(&file, bytes).map(|()| true),
            Expect::Rev(rev) => write_existing_if(&file, bytes, || {
                written();
                is_at(&file, path, rev)
            }),
        };
        match wrote {
            Ok(true) => Ok(content_hash(bytes)),
            Ok(false) => Err(SyncError::conflict(path)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                Err(SyncError::conflict(path))
            },
            Err(err) => Err(SyncError::io(&file, err)),
        }
    }
}

/// What it means that the root cannot be looked at: one that is gone, or whose mount is
/// dead, has vanished. Its name is the writer's, so the error does not carry it.
fn root_error(err: io::Error) -> SyncError {
    let gone = [io::ErrorKind::NotFound, io::ErrorKind::NotConnected];
    if gone.contains(&err.kind()) {
        SyncError::Vanished
    } else {
        SyncError::Io {
            path: "the sync folder".to_owned(),
            source: err,
        }
    }
}

/// Whether the file of vault path `path` still is at `rev`.
fn is_at(file: &Path, path: &str, rev: &str) -> io::Result<bool> {
    if layout::refuse_long_blob(file, path).is_err() {
        return Ok(false);
    }
    Ok(read_optional(file)?.is_some_and(|bytes| content_hash(&bytes) == rev))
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

pub use gated::{Gate, GatedFolder};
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
        self.put_watched(path, bytes, expect, || ())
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
mod blob_hash_tests;
#[cfg(test)]
mod blob_tests;
mod gated;
mod half;
#[cfg(test)]
#[cfg(unix)]
mod link_tests;
mod listing;
#[cfg(test)]
#[cfg(unix)]
mod put_tests;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod tests;
