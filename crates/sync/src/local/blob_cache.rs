//! Hashes of image blobs, kept with the file's stamp so an unchanged blob is not read again.
//!
//! The stamp is the length, inode, modification time and change time (Unix), plus the time
//! the hash was taken. A stamp is reused only when all of them still match, the hash was
//! taken before the file's last change by more than 2 s, and the clock has not gone
//! back. Anything else reads the blob again. Windows' std offers no file id or change time,
//! so there every blob is read again.

use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wa_vault::fsx::{read_optional, write_atomic};

use crate::encode::content_hash;
use crate::error::SyncError;

const VERSION: u32 = 1;
/// Coarse modification times (FAT: 2 s) can hide a write made just after a read.
const MARGIN_NS: i64 = 2_000_000_000;

/// What identifies a file's bytes without reading them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fingerprint {
    pub(crate) len: u64,
    pub(crate) ino: u64,
    pub(crate) mtime_ns: i64,
    pub(crate) ctime_ns: i64,
}

/// A blob's hash and the stamp of the file it was taken from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stamp {
    pub(crate) hash: String,
    pub(crate) fingerprint: Fingerprint,
    /// When the hash was taken, before the bytes were read.
    pub(crate) hashed_at_ns: i64,
}

/// The stamps of the blobs of one working copy, by vault path.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BlobCache {
    version: u32,
    pub(crate) blobs: BTreeMap<String, Stamp>,
}

/// The hash of one blob, and whether its file was read to get it.
#[derive(Debug)]
pub(crate) struct Hashed {
    pub(crate) hash: String,
    /// How many bytes the hashed file has.
    pub(crate) len: u64,
    /// Kept for the next round; `None` when the file changed while it was read.
    pub(crate) stamp: Option<Stamp>,
    pub(crate) read: bool,
}

impl BlobCache {
    /// A cache holding `blobs`.
    pub(crate) const fn of(blobs: BTreeMap<String, Stamp>) -> Self {
        Self {
            version: VERSION,
            blobs,
        }
    }

    /// Forgets every hash taken `age_ns` or longer before `now`, or all without a clock: the
    /// blobs are then read again, which finds damage that changed no stamp.
    pub(crate) fn forget_older(&mut self, now: Option<i64>, age_ns: i64) {
        self.blobs.retain(|_, stamp| {
            now.is_some_and(|now| now.saturating_sub(stamp.hashed_at_ns) < age_ns)
        });
    }

    /// Loads the cache saved at `file`. A missing, damaged or unknown file is an empty cache:
    /// every blob is then read once.
    pub(crate) fn load(file: &Path) -> Self {
        let parsed = read_optional(file)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok());
        parsed
            .filter(|cache| cache.version == VERSION)
            .unwrap_or_else(|| Self::of(BTreeMap::new()))
    }

    /// Saves the cache at `file`, atomically.
    pub(crate) fn save(&self, file: &Path) -> Result<(), SyncError> {
        let bytes = serde_json::to_vec(self).map_err(|_err| SyncError::state(file))?;
        write_atomic(file, &bytes).map_err(|err| SyncError::io(file, err))
    }

    /// The stamp kept for the blob at `path`.
    pub(crate) fn get(&self, path: &str) -> Option<&Stamp> {
        self.blobs.get(path)
    }
}

/// The file next to the sync state that holds its blob cache.
pub(crate) fn sidecar(state_file: &Path) -> PathBuf {
    let mut name = state_file.as_os_str().to_owned();
    name.push(".blobs");
    PathBuf::from(name)
}

/// Hashes the blob `file` (vault path `path`), reading it only when its stamp is not
/// reusable. `None` when there is no such file.
pub(crate) fn hash(
    file: &Path,
    path: &str,
    cache: &BlobCache,
) -> Result<Option<Hashed>, SyncError> {
    hash_at(file, path, cache, now_ns())
}

/// [`hash()`] when the clock says `now`.
pub(crate) fn hash_at(
    file: &Path,
    path: &str,
    cache: &BlobCache,
    now: Option<i64>,
) -> Result<Option<Hashed>, SyncError> {
    let before = match fs::metadata(file) {
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(SyncError::io(file, err)),
    };
    crate::layout::refuse_long_blob(file, path)?;
    let cached = cache
        .get(path)
        .zip(now)
        .filter(|(stamp, now)| reusable(stamp, &before, *now));
    if let Some((stamp, _)) = cached {
        return Ok(Some(Hashed {
            hash: stamp.hash.clone(),
            len: before.len(),
            stamp: Some(stamp.clone()),
            read: false,
        }));
    }
    let Some(bytes) = read_optional(file).map_err(|err| SyncError::io(file, err))? else {
        return Ok(None);
    };
    let hash = content_hash(&bytes);
    let stamp = stamp_after(file, &before, now, &hash);
    Ok(Some(Hashed {
        hash,
        len: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        stamp,
        read: true,
    }))
}

/// The stamp for bytes read between `before` and now, if the file did not change meanwhile.
fn stamp_after(file: &Path, before: &Metadata, now: Option<i64>, hash: &str) -> Option<Stamp> {
    let fingerprint = fingerprint(before)?;
    let after = fingerprint_of(file)?;
    let hashed_at_ns = now?;
    same(&after, &fingerprint).then(|| Stamp {
        hash: hash.to_owned(),
        fingerprint,
        hashed_at_ns,
    })
}

fn fingerprint_of(file: &Path) -> Option<Fingerprint> {
    let meta = fs::metadata(file).ok()?;
    fingerprint(&meta)
}

/// Whether `stamp` still describes the file `meta` and the hash can be reused.
fn reusable(stamp: &Stamp, meta: &Metadata, now: i64) -> bool {
    let Some(current) = fingerprint(meta) else {
        return false;
    };
    let changed = stamp.fingerprint.mtime_ns.max(stamp.fingerprint.ctime_ns);
    cfg!(unix)
        && same(&current, &stamp.fingerprint)
        && stamp.hashed_at_ns <= now
        && stamp
            .hashed_at_ns
            .checked_sub(changed)
            .is_some_and(|gap| gap > MARGIN_NS)
}

/// Whether two fingerprints agree on every field.
const fn same(a: &Fingerprint, b: &Fingerprint) -> bool {
    a.len == b.len && a.ino == b.ino && a.mtime_ns == b.mtime_ns && a.ctime_ns == b.ctime_ns
}

/// The unix identity of a file: length, inode, modification and change time.
#[cfg(unix)]
fn fingerprint(meta: &Metadata) -> Option<Fingerprint> {
    use std::os::unix::fs::MetadataExt as _;
    Some(Fingerprint {
        len: meta.len(),
        ino: meta.ino(),
        mtime_ns: nanos(meta.mtime(), meta.mtime_nsec())?,
        ctime_ns: nanos(meta.ctime(), meta.ctime_nsec())?,
    })
}

/// Windows: the stable std gives no file id or change time, so [`reusable`] is always false
/// there; the length and modification time are kept for the stamp's shape only.
#[cfg(not(unix))]
fn fingerprint(meta: &Metadata) -> Option<Fingerprint> {
    Some(Fingerprint {
        len: meta.len(),
        ino: 0,
        mtime_ns: nanos_of(meta.modified().ok()?)?,
        ctime_ns: 0,
    })
}

fn nanos_of(time: SystemTime) -> Option<i64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_nanos()).ok()
}

#[cfg(unix)]
fn nanos(secs: i64, nsec: i64) -> Option<i64> {
    secs.checked_mul(1_000_000_000)?.checked_add(nsec)
}

/// The current time in nanoseconds since the Unix epoch; `None` before it.
pub(crate) fn now_ns() -> Option<i64> {
    nanos_of(SystemTime::now())
}
