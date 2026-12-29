//! Rounds with a remote that notes its calls and lets something happen during one, and with
//! a sink that answers only what it must.

mod keep;
mod passphrase;
mod quiet;

use std::path::Path;

use wa_vault::{Header, HeaderMerge, Vault};

use crate::layout::HEADER;
use crate::lineage::Relation;
use crate::testkit::{DAMAGED, Kept, Replica};
use crate::{
    ConflictSink, Content, Expect, MemoryRemote, Remote, RemoteEntry, SyncError, SyncReport,
    sync_once,
};

/// What happens during a call: the call, its path and what the remote holds.
type During<'a> = Box<dyn FnMut(&str, &str, &mut MemoryRemote) + 'a>;

/// A remote that notes every call; `during` runs once the call has its answer.
pub(super) struct Watched<'a> {
    pub(super) inner: &'a mut MemoryRemote,
    /// Every call so far, as `get <path>`.
    pub(super) calls: Vec<String>,
    /// Files it lists as unreadable, though it would give them.
    pub(super) unreadable: Vec<String>,
    during: During<'a>,
}

impl<'a> Watched<'a> {
    /// A remote during whose calls nothing happens.
    pub(super) fn new(inner: &'a mut MemoryRemote) -> Self {
        Self::with(inner, |_, _, _| {})
    }

    /// A remote during whose calls `during` runs.
    pub(super) fn with(
        inner: &'a mut MemoryRemote,
        during: impl FnMut(&str, &str, &mut MemoryRemote) + 'a,
    ) -> Self {
        Self {
            inner,
            calls: Vec::new(),
            unreadable: Vec::new(),
            during: Box::new(during),
        }
    }

    fn note(&mut self, call: &str, path: &str) {
        self.calls.push(format!("{call} {path}").trim().to_owned());
        (self.during)(call, path, self.inner);
    }
}

impl Remote for Watched<'_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, SyncError> {
        let mut listed = self.inner.list()?;
        for entry in &mut listed {
            if self.unreadable.contains(&entry.path) {
                *entry = RemoteEntry::unreadable(entry.path.clone());
            }
        }
        self.note("list", "");
        Ok(listed)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        let found = self.inner.get(path);
        self.note("get", path);
        found
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, SyncError> {
        let written = self.inner.put(path, bytes, expect);
        self.note("put", path);
        written
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        let deleted = self.inner.delete(path, rev);
        self.note("delete", path);
        deleted
    }
}

/// A sink with only the methods a sink must have. Objects are judged and kept by
/// [`Kept`], real headers as the app does.
pub(super) struct Plain<'a> {
    pub(super) kept: &'a mut Kept,
    /// How often it still keeps a version; after that it answers as a locked vault.
    pub(super) keeps: usize,
    /// The open vault, to join headers of format 3.
    pub(super) vault: Option<&'a Vault>,
    /// Where damaged versions are set aside instead of being kept as objects, if anywhere.
    pub(super) damaged: Option<Vec<Vec<u8>>>,
}

impl<'a> Plain<'a> {
    /// A sink that keeps up to `keeps` versions, damaged ones too, as objects.
    pub(super) const fn new(kept: &'a mut Kept, keeps: usize, vault: Option<&'a Vault>) -> Self {
        Self {
            kept,
            keeps,
            vault,
            damaged: None,
        }
    }
}

impl ConflictSink for Plain<'_> {
    fn may_start_empty(&self) -> bool {
        self.kept.may_start_empty()
    }

    fn check(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError> {
        self.kept.check(path, theirs)
    }

    fn inspect(&self, path: &str, version: &[u8]) -> Content {
        if path == HEADER && Header::parse(version).is_ok() {
            return Content::Live;
        }
        self.kept.inspect(path, version)
    }

    fn relation(&self, path: &str, ours: &[u8], theirs: &[u8]) -> Relation {
        for version in [ours, theirs] {
            let found = self.inspect(path, version);
            let readable = matches!(found, Content::Live | Content::Gone);
            assert!(readable, "asked how a {found:?} version relates");
        }
        self.kept.relation(path, ours, theirs)
    }

    fn keep(
        &mut self,
        path: &str,
        version: &[u8],
        instead: &[u8],
    ) -> Result<Option<String>, SyncError> {
        let Some(left) = self.keeps.checked_sub(1) else {
            return Err(SyncError::Conflict(path.to_owned()));
        };
        self.keeps = left;
        if let Some(damaged) = self.damaged.as_mut().filter(|_| version == DAMAGED) {
            damaged.push(version.to_vec());
            return Ok(None);
        }
        self.kept.keep(path, version, instead)
    }

    fn keep_header(&mut self, bytes: &[u8]) -> Result<(), SyncError> {
        self.kept.keep_header(bytes)
    }

    fn merge_header(&self, ours: &[u8], theirs: &[u8]) -> Result<HeaderMerge, SyncError> {
        let merged = match self.vault {
            Some(vault) => wa_vault::merge_header(vault, ours, theirs),
            None => wa_vault::merge_headers(ours, theirs),
        };
        merged.map_err(|_err| SyncError::Refused)
    }
}

/// One round of `replica` with a [`Plain`] sink that keeps up to `keeps` versions.
pub(super) fn plain_round(
    replica: &mut Replica,
    remote: &mut dyn Remote,
    keeps: usize,
    vault: Option<&Vault>,
) -> SyncReport {
    let mut sink = Plain::new(&mut replica.kept, keeps, vault);
    sync_once(&replica.root, remote, &mut replica.state, &mut sink).unwrap()
}

/// Writes `bytes` to `path` of the working copy at `root`, as the app would meanwhile.
pub(super) fn type_in(root: &Path, path: &str, bytes: &[u8]) {
    wa_vault::fsx::write_atomic(&root.join(path), bytes).unwrap();
}
