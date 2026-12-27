//! The pictures waiting to be purged (ADR 0027), kept as ids in a device-local file so that a
//! lock or a restart does not forget them. A file that does not read holds nothing.

use std::collections::BTreeSet;
use std::path::PathBuf;

use wa_domain::Id;

use crate::files;
use crate::paths::Paths;

/// The file of the queue, in the slot's `local/`.
pub(crate) const FILE: &str = "picture-purges.json";

/// Adds the pictures waiting in the slot `from` to those waiting in `to`, the slot a re-key or
/// its follower moves to (WB-71). Doing it again adds nothing. A failure is logged and never
/// stops the move: such a picture only stays, unused.
pub(crate) fn carry(from: &Paths, to: &Paths) {
    let waiting = PurgeQueue::load(from.local().join(FILE)).waiting();
    if !waiting.is_empty() {
        PurgeQueue::load(to.local().join(FILE)).add(waiting);
    }
}

/// Picture ids waiting for a purge.
#[derive(Debug, Default)]
pub(crate) struct PurgeQueue {
    /// Where the ids are kept; in memory only without it.
    file: Option<PathBuf>,
    ids: BTreeSet<[u8; 16]>,
    /// The ids that were waiting when the running sync round began.
    armed: BTreeSet<[u8; 16]>,
}

impl PurgeQueue {
    /// Reads the queue kept in `file`.
    pub(crate) fn load(file: PathBuf) -> Self {
        let kept: Vec<Id<()>> = files::read_or_default(&file, "the pictures waiting for a purge");
        Self {
            ids: kept.iter().map(|id| *id.as_bytes()).collect(),
            file: Some(file),
            armed: BTreeSet::new(),
        }
    }

    /// Every id waiting.
    pub(crate) fn waiting(&self) -> BTreeSet<[u8; 16]> {
        self.ids.clone()
    }

    /// Adds `ids` and keeps the queue.
    pub(crate) fn add(&mut self, ids: impl IntoIterator<Item = [u8; 16]>) {
        let before = self.ids.len();
        self.ids.extend(ids);
        if self.ids.len() != before {
            self.save();
        }
    }

    /// Takes `ids` out and keeps the queue.
    pub(crate) fn remove(&mut self, ids: &[[u8; 16]]) {
        let before = self.ids.len();
        self.ids.retain(|id| !ids.contains(id));
        if self.ids.len() != before {
            self.save();
        }
    }

    /// Forgets every id in memory; the caller removes the file.
    pub(crate) fn forget(&mut self) {
        self.ids.clear();
        self.armed.clear();
    }

    /// Notes that a sync round begins: what waits now may be purged when it succeeds.
    pub(crate) fn arm(&mut self) {
        self.armed.clone_from(&self.ids);
    }

    /// The ids that waited when the round that just succeeded began.
    pub(crate) fn take_armed(&mut self) -> BTreeSet<[u8; 16]> {
        let armed = std::mem::take(&mut self.armed);
        armed.intersection(&self.ids).copied().collect()
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let ids: Vec<Id<()>> = self.ids.iter().map(|id| Id::from_bytes(*id)).collect();
        if let Err(err) = files::write_json(file, &ids) {
            log::warn!("the pictures waiting for a purge could not be kept: {err}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PurgeQueue;

    #[test]
    fn an_id_queued_after_a_round_began_waits_for_the_next() {
        let mut queue = PurgeQueue::default();
        queue.add([[1; 16]]);
        queue.arm();
        queue.add([[2; 16]]);
        assert_eq!(
            queue.take_armed().into_iter().collect::<Vec<_>>(),
            [[1; 16]]
        );
        assert!(queue.take_armed().is_empty(), "taken once per round");
    }
}
