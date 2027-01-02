//! Writes that never replace: of several callers, exactly one wins.

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::{Folders, make_folders, parent_of, remove_optional, replace_if, write_temp};

/// Numbers the temp files of [`write_new`] on Windows, so racing callers never share one.
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
/// Stands in for the folder lock on a system that has none for the folder.
static NO_LOCKS: Mutex<()> = Mutex::new(());

/// Like [`write_atomic`](super::write_atomic), but only if `path` does not exist yet: of
/// several concurrent callers, in any process, exactly one succeeds.
///
/// The check and the rename happen under a lock on the folder, which the system drops when
/// the process ends, so a crash leaves at most a temp file. No hard link: Android forbids
/// them. Without folder locks (some network file systems) it fails and writes nothing.
/// On Android alone an unsupported lock gives way to a lock of this process: no other
/// program of ours writes there. Windows cannot lock a folder: there a hard link from a
/// temp file of its own decides.
///
/// `path` is looked at again once the temp file is on disk. A program that ignores the
/// lock, such as a sync tool, can still create it between that look and the rename.
///
/// # Errors
/// [`io::ErrorKind::AlreadyExists`] if `path` exists; other I/O errors.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_new_locked(path, bytes, File::lock, cfg!(target_os = "android"))
}

/// [`write_new`] that takes the folder lock with `lock`; `alone` says that an unsupported
/// lock may give way to a lock of this process.
fn write_new_locked(
    path: &Path,
    bytes: &[u8],
    lock: impl FnOnce(&File) -> io::Result<()>,
    alone: bool,
) -> io::Result<()> {
    let parent = parent_of(path)?;
    make_folders(parent, Folders::Shared)?;
    if cfg!(windows) {
        return write_new_linked(path, bytes);
    }
    let folder = File::open(parent)?;
    let _held = hold(&folder, lock, alone)?;
    install_new(path, bytes, || ())?;
    folder.sync_all()
}

/// Locks `folder`, or this process when that is allowed and the folder cannot be locked.
fn hold(
    folder: &File,
    lock: impl FnOnce(&File) -> io::Result<()>,
    alone: bool,
) -> io::Result<Option<MutexGuard<'static, ()>>> {
    match lock(folder) {
        Ok(()) => Ok(None),
        Err(err) if alone && err.kind() == io::ErrorKind::Unsupported => Ok(Some(
            NO_LOCKS.lock().unwrap_or_else(PoisonError::into_inner),
        )),
        Err(err) => Err(err),
    }
}

/// Puts `bytes` at `path` if nothing is there, before the temp file is written and again
/// after; `written` runs between the two.
fn install_new(path: &Path, bytes: &[u8], mut written: impl FnMut()) -> io::Result<()> {
    let exists = io::ErrorKind::AlreadyExists;
    if !is_absent(path)? {
        return Err(exists.into());
    }
    let (_parent, temp_path) = write_temp(path, bytes, ".tmp-new", Folders::Existing)?;
    let absent = || {
        written();
        is_absent(path)
    };
    if replace_if(&temp_path, path, absent)? {
        Ok(())
    } else {
        Err(exists.into())
    }
}

/// Whether nothing is at `path`. What cannot be looked at may be there: that is an error.
fn is_absent(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(err) => Err(err),
    }
}

/// [`write_new`] without a folder lock: a hard link from a temp file of this call's own
/// fails if `path` exists, so of racing callers exactly one wins. A crash leaves at most
/// that temp file. Needs hard links (NTFS has them; FAT drives do not).
pub(super) fn write_new_linked(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let count = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(".tmp-new-{}-{count}", std::process::id());
    let (_parent, temp_path) = write_temp(path, bytes, &suffix, Folders::Existing)?;
    let linked = fs::hard_link(&temp_path, path);
    remove_optional(&temp_path)?;
    linked
}

#[cfg(test)]
mod tests {
    use std::fs;
    #[cfg(not(windows))]
    use std::fs::File;
    use std::io::{self, ErrorKind};
    use std::path::Path;

    use super::super::{write_atomic, write_existing_if};
    use super::install_new;
    #[cfg(not(windows))]
    use super::write_new_locked;

    /// A lock the file system does not offer.
    #[cfg(not(windows))]
    fn unsupported(_folder: &File) -> io::Result<()> {
        Err(ErrorKind::Unsupported.into())
    }

    /// Puts `bytes` at `path` as a sync tool does: through a temp file of its own.
    fn sync_tool(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let temp = path.with_extension("theirs");
        write_atomic(&temp, bytes)?;
        fs::rename(temp, path)
    }

    /// How many files `folder` holds.
    fn files(folder: &Path) -> usize {
        fs::read_dir(folder).unwrap().count()
    }

    #[cfg(not(windows))]
    #[test]
    fn an_unsupported_lock_gives_way_only_where_allowed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let refused = write_new_locked(&path, b"x", unsupported, false).unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::Unsupported);
        assert_eq!(files(dir.path()), 0, "nothing written");
        let denied = |_: &File| Err(ErrorKind::PermissionDenied.into());
        let other = write_new_locked(&path, b"x", denied, true).unwrap_err();
        assert_eq!(other.kind(), ErrorKind::PermissionDenied);
        assert_eq!(files(dir.path()), 0, "only an unsupported lock gives way");
        write_new_locked(&path, b"first", unsupported, true).unwrap();
        let again = write_new_locked(&path, b"second", unsupported, true).unwrap_err();
        assert_eq!(again.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"first");
        assert_eq!(files(dir.path()), 1, "no temp file");
    }

    #[cfg(not(windows))]
    #[test]
    fn without_folder_locks_there_is_still_one_winner() {
        let race = |path: &Path| {
            let write = |byte| write_new_locked(path, &[byte; 4096], unsupported, true);
            std::thread::scope(|scope| {
                let mut racers = Vec::new();
                for byte in 0..8_u8 {
                    racers.push(scope.spawn(move || write(byte).is_ok().then_some(byte)));
                }
                let done = racers.into_iter().filter_map(|it| it.join().unwrap());
                done.collect::<Vec<u8>>()
            })
        };
        for _ in 0..20 {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("vault.json");
            let won = race(&path);
            assert_eq!(won.len(), 1, "one winner");
            assert_eq!(fs::read(&path).unwrap(), [won[0]; 4096]);
        }
    }

    #[test]
    fn a_file_put_there_while_ours_is_written_stays() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vault.json");
        let theirs = || sync_tool(&path, b"theirs").unwrap();
        let lost = install_new(&path, b"ours", theirs).unwrap_err();
        assert_eq!(lost.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(files(dir.path()), 1, "no temp file");
    }

    #[test]
    fn a_replacement_writes_nothing_when_the_last_look_says_no() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("page.wa");
        write_atomic(&path, b"old").unwrap();
        let temp = dir.path().join("page.wa.tmp-write");
        let wrote = write_existing_if(&path, b"ours", || {
            assert_eq!(fs::read(&temp).unwrap(), b"ours", "on disk before the look");
            sync_tool(&path, b"theirs").map(|()| false)
        });
        assert!(!wrote.unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(files(dir.path()), 1, "no temp file");
        let failed = write_existing_if(&path, b"ours", || Err(ErrorKind::PermissionDenied.into()));
        assert_eq!(failed.unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(fs::read(&path).unwrap(), b"theirs");
        assert_eq!(files(dir.path()), 1, "no temp file");
        assert!(write_existing_if(&path, b"ours", || Ok(true)).unwrap());
        assert_eq!(fs::read(&path).unwrap(), b"ours");
    }
}
