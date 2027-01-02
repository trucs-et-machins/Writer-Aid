//! A folder the system can close to the app, as Android does with shared storage. A closed
//! folder does not refuse: it shows only the files the app made itself. So nothing it lists
//! or misses counts unless the system said the folder was open.

use std::fmt;
use std::path::PathBuf;

use super::{FolderRemote, half};
use crate::error::{RemoteError, SyncError};
use crate::remote::{Expect, Remote, RemoteEntry};

/// What the system says about the folder right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// The app may use all of it.
    Open,
    /// The app may not.
    Closed,
    /// The system did not answer.
    Unknown,
}

/// Why a call fails when the system does not answer.
const NO_ANSWER: &str = "the system did not say whether the sync folder may be used";

/// A [`FolderRemote`] whose answers count only while the system says the folder is open.
///
/// - `list` asks before and after: any listing, or listing error, is replaced by
///   [`SyncError::NoAccess`] or [`SyncError::Offline`] unless both answers are "open".
/// - `put` and `delete` ask first, so nothing is written over a file that only looks missing.
/// - `get`, `put` and `delete` ask after an error. Every error, `NotFound` and
///   `Conflict` too, gives way: a closed folder hides files, and without an answer nobody
///   can tell a hidden file from a missing or changed one. `Offline` only means "later".
/// - A success is not questioned afterwards: real bytes were read or written.
///
/// A folder closed and opened again between the two questions is not noticed.
pub struct GatedFolder {
    folder: FolderRemote,
    gate: Box<dyn FnMut() -> Gate + Send>,
}

impl GatedFolder {
    /// The existing folder `root`, with `gate` answering whether it is open. The question
    /// may block, so no lock that the answer needs may be held during a call.
    pub fn new(root: impl Into<PathBuf>, gate: Box<dyn FnMut() -> Gate + Send>) -> Self {
        Self {
            folder: FolderRemote::new(root),
            gate,
        }
    }

    /// Whether the folder holds part of a vault whose `header` (a place path) has not arrived:
    /// a sync tool is still copying it, and a first upload would add a second header.
    ///
    /// # Errors
    /// [`SyncError::NoAccess`] or [`SyncError::Offline`] unless the folder is open before and
    /// after; I/O errors.
    pub fn half_copied(&mut self, header: &str) -> Result<bool, RemoteError> {
        self.open_now()?;
        let found = half::copied(self.folder.root(), header);
        self.open_now()?;
        found
    }

    /// Fails unless the folder is open now.
    fn open_now(&mut self) -> Result<(), RemoteError> {
        match (self.gate)() {
            Gate::Open => Ok(()),
            Gate::Closed => Err(SyncError::NoAccess),
            Gate::Unknown => Err(SyncError::Offline(NO_ANSWER.to_owned())),
        }
    }

    /// `result`, whose error counts only if the folder is open now.
    fn judged<T>(&mut self, result: Result<T, RemoteError>) -> Result<T, RemoteError> {
        if result.is_err() {
            self.open_now()?;
        }
        result
    }
}

impl fmt::Debug for GatedFolder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GatedFolder").finish_non_exhaustive()
    }
}

impl Remote for GatedFolder {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.open_now()?;
        let listed = self.folder.list();
        self.open_now()?;
        listed
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        let got = self.folder.get(path);
        self.judged(got)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.open_now()?;
        let put = self.folder.put(path, bytes, expect);
        self.judged(put)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.open_now()?;
        let deleted = self.folder.delete(path, rev);
        self.judged(deleted)
    }
}

#[cfg(test)]
mod phone;
#[cfg(test)]
mod revoked_tests;
#[cfg(test)]
mod tests;
