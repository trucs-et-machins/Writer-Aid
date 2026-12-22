//! What one carry pass brought across: counts, and the blobs it wrote.

use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Carried {
    /// Files newly written into the new folder.
    pub(crate) written: u32,
    /// Files the new folder already holds, opened and left alone.
    pub(crate) present: u32,
    /// Damaged copies set aside under `kept/` before the good one was written.
    pub(crate) repaired: u32,
    /// Files that cannot be opened as their object; they stay and are retried.
    pub(crate) unreadable: u32,
    /// Reads or writes that failed; they stay and are retried.
    pub(crate) failed: u32,
    /// Ids of the blobs written into the new folder.
    pub(crate) rewritten: BTreeSet<[u8; 16]>,
}

impl Carried {
    /// Files still to bring across at a later start.
    pub(crate) const fn pending(&self) -> u32 {
        self.unreadable.saturating_add(self.failed)
    }

    /// Adds `other`'s counts to these.
    pub(crate) fn add(&mut self, other: Self) {
        self.written = self.written.saturating_add(other.written);
        self.present = self.present.saturating_add(other.present);
        self.repaired = self.repaired.saturating_add(other.repaired);
        self.unreadable = self.unreadable.saturating_add(other.unreadable);
        self.failed = self.failed.saturating_add(other.failed);
        self.rewritten.extend(other.rewritten);
    }
}
