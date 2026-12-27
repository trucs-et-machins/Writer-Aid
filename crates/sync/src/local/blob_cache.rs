//! Hashes of image blobs, kept with the file's stamp so an unchanged blob is not read again.
//!
//! The stamp is the file's fingerprint (length, file id and times, see `fingerprint`), plus
//! the time the hash was taken. A stamp is reused only when the fingerprint still matches, the
//! hash was taken more than 2 s after the file's last change, and the clock has not gone back.
//! Anything else reads the blob again. On Windows, which gives no change time, a hash is also
//! dropped after a day.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use wa_vault::fsx::{read_optional, write_atomic};

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::local::fingerprint::{Fingerprint, fingerprint};

const VERSION: u32 = 1;
/// Coarse modification times (FAT: 2 s) can hide a write made just after a read.
const MARGIN_NS: i64 = 2_000_000_000;
/// How long a hash may be reused where a change can leave no trace: a day.
pub(crate) const DAY_NS: i64 = 24 * 3_600 * 1_000_000_000;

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
<<<<<<< HEAD
    let meta = match fs::metadata(file) {
=======
    let before = match fs::metadata(file) {
>>>>>>> origin/main
        Ok(meta) => meta,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(SyncError::io(file, err)),
    };
    crate::layout::refuse_long_blob(file, path)?;
<<<<<<< HEAD
    let before = fingerprint(file, &meta);
=======
>>>>>>> origin/main
    let cached = cache
        .get(path)
        .zip(now)
        .filter(|(stamp, now)| before.is_some_and(|current| reusable(stamp, &current, *now)));
    if let Some((stamp, _)) = cached {
        return Ok(Some(Hashed {
            hash: stamp.hash.clone(),
<<<<<<< HEAD
            len: stamp.fingerprint.len,
=======
            len: before.len(),
>>>>>>> origin/main
            stamp: Some(stamp.clone()),
            read: false,
        }));
    }
    let Some(bytes) = read_optional(file).map_err(|err| SyncError::io(file, err))? else {
        return Ok(None);
    };
    let hash = content_hash(&bytes);
    let stamp = stamp_after(file, before, now, &hash);
    Ok(Some(Hashed {
        hash,
        len: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        stamp,
        read: true,
    }))
}

/// The stamp for bytes read between `before` and now, if the file did not change meanwhile.
fn stamp_after(
    file: &Path,
    before: Option<Fingerprint>,
    now: Option<i64>,
    hash: &str,
) -> Option<Stamp> {
    let before = before?;
    let after = fingerprint(file, &fs::metadata(file).ok()?)?;
    let hashed_at_ns = now?;
    (after == before).then(|| Stamp {
        hash: hash.to_owned(),
        fingerprint: before,
        hashed_at_ns,
    })
}

/// Whether `stamp` still describes the file `current` and the hash can be reused.
fn reusable(stamp: &Stamp, current: &Fingerprint, now: i64) -> bool {
    let age = now.saturating_sub(stamp.hashed_at_ns);
    *current == stamp.fingerprint
        && age >= 0
        && (cfg!(unix) || age < DAY_NS)
        && stamp
            .hashed_at_ns
            .checked_sub(current.changed_ns())
            .is_some_and(|gap| gap > MARGIN_NS)
}

fn nanos_of(time: SystemTime) -> Option<i64> {
    let since = time.duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(since.as_nanos()).ok()
}

/// The current time in nanoseconds since the Unix epoch; `None` before it.
pub(crate) fn now_ns() -> Option<i64> {
    nanos_of(SystemTime::now())
}
