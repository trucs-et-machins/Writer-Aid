//! What tells an unchanged file without reading it: length, file id and two times.
//!
//! Unix has a change time that no program can set back, so a match there means the bytes were
//! not rewritten. Windows has one too, but neither stable std nor a safe crate gives it. There
//! the creation time stands in: a replaced file has another id and a rewritten one another
//! modification time, but a rewrite in place that also sets the old modification time back
//! goes unseen. That is why hashes last at most a day on Windows (`blob_cache`, ADR 0032).

use std::fs::Metadata;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// 1601-01-01, where Windows counts from, to 1970-01-01, in steps of 100 ns.
#[cfg(any(windows, test))]
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

/// What identifies a file's bytes without reading them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fingerprint {
    pub(crate) len: u64,
    /// The inode; on Windows the file index.
    pub(crate) ino: u64,
    pub(crate) mtime_ns: i64,
    /// The change time; on Windows the creation time.
    pub(crate) ctime_ns: i64,
}

impl Fingerprint {
    /// The later of the two times: the file's last change that left a trace.
    pub(crate) fn changed_ns(&self) -> i64 {
        self.mtime_ns.max(self.ctime_ns)
    }
}

/// The fingerprint of `file`, whose metadata is `meta`; `None` when a field is missing.
#[cfg(unix)]
pub(crate) fn fingerprint(_file: &Path, meta: &Metadata) -> Option<Fingerprint> {
    use std::os::unix::fs::MetadataExt as _;
    Some(Fingerprint {
        len: meta.len(),
        ino: meta.ino(),
        mtime_ns: nanos(meta.mtime(), meta.mtime_nsec())?,
        ctime_ns: nanos(meta.ctime(), meta.ctime_nsec())?,
    })
}

#[cfg(unix)]
fn nanos(secs: i64, nsec: i64) -> Option<i64> {
    secs.checked_mul(1_000_000_000)?.checked_add(nsec)
}

/// The fingerprint of `file`; `None` when a field is missing. Opens the file for its
/// attributes only, as std's own `metadata` does: no byte is read, and a file that a cloud
/// client keeps online is not downloaded.
#[cfg(windows)]
pub(crate) fn fingerprint(file: &Path, _meta: &Metadata) -> Option<Fingerprint> {
    use std::os::windows::fs::OpenOptionsExt as _;
    let open = std::fs::OpenOptions::new().access_mode(0).open(file).ok()?;
    let info = winapi_util::file::information(&open).ok()?;
    from_windows(
        info.file_size(),
        info.file_index(),
        info.last_write_time()?,
        info.creation_time()?,
    )
}

/// A fingerprint from Windows' fields. `None` for a file index of all zeros or all ones, which
/// a file system without usable ids gives (some network drives; `ReFS` ids over 64 bits).
#[cfg(any(windows, test))]
fn from_windows(len: u64, index: u64, written: u64, created: u64) -> Option<Fingerprint> {
    if index == 0 || index == u64::MAX {
        return None;
    }
    Some(Fingerprint {
        len,
        ino: index,
        mtime_ns: ticks_to_ns(written)?,
        ctime_ns: ticks_to_ns(created)?,
    })
}

/// A Windows file time in nanoseconds since the Unix epoch.
#[cfg(any(windows, test))]
fn ticks_to_ns(ticks: u64) -> Option<i64> {
    i64::try_from(ticks)
        .ok()?
        .checked_sub(UNIX_EPOCH_TICKS)?
        .checked_mul(100)
}

#[cfg(test)]
mod tests {
    use super::{Fingerprint, from_windows, ticks_to_ns};

    /// 2001-09-09 01:46:40 UTC, a billion seconds after the Unix epoch, as a file time.
    const BILLION: u64 = 126_444_736_000_000_000;

    #[test]
    fn a_windows_file_time_becomes_unix_nanoseconds() {
        assert_eq!(ticks_to_ns(BILLION), Some(1_000_000_000_000_000_000));
        assert_eq!(ticks_to_ns(BILLION + 1), Some(1_000_000_000_000_000_100));
        assert_eq!(ticks_to_ns(u64::MAX), None, "too large, never wrapped");
    }

    #[test]
    fn windows_fields_make_a_fingerprint_and_creation_counts_as_a_change() {
        let made = from_windows(7, 42, BILLION, BILLION + 10).unwrap();
        let want = Fingerprint {
            len: 7,
            ino: 42,
            mtime_ns: 1_000_000_000_000_000_000,
            ctime_ns: 1_000_000_000_000_001_000,
        };
        assert_eq!(made, want);
        assert_eq!(made.changed_ns(), want.ctime_ns, "the later time");
    }

    #[test]
    fn a_drive_without_file_ids_gives_no_fingerprint() {
        for index in [0, u64::MAX] {
            assert_eq!(from_windows(7, index, BILLION, BILLION), None, "{index}");
        }
    }
}
