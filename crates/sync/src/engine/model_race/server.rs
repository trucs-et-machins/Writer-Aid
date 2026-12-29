//! A server that checks a condition first and writes later, seen through the read-back.

use std::fmt;

use super::super::model::Op;
use super::devices::Headers;
use super::world::RaceWorld;
use crate::layout::HEADER;
use crate::testkit::text;
use crate::{Expect, Remote, RemoteEntry, RemoteError, SyncError};

/// The content and revision of a file.
pub(super) type Stored = (Vec<u8>, String);

/// When a write lands whose condition held when it was sent.
#[derive(Debug, Clone, Copy)]
pub(super) enum Lands {
    /// After what the others do meanwhile, before the read-back.
    AfterOthers,
    /// After this many more calls of any device: during a round of another device, after
    /// the read-back, or rounds later.
    AfterCalls(usize),
}

impl Lands {
    pub(super) const fn calls(self) -> Option<usize> {
        match self {
            Self::AfterCalls(calls) => Some(calls),
            Self::AfterOthers => None,
        }
    }
}

/// What the sender of a put learns.
#[derive(Debug, Clone, Copy)]
pub(super) enum Reply {
    /// The outcome of the read-back.
    Answered,
    /// Offline: cut after the write was sent, before the read-back.
    Cut,
    /// Offline: the read-back reached the server and failed.
    ReadBackFails,
}

/// What happens to one put whose condition holds.
#[derive(Debug, Clone)]
pub(super) struct Fate {
    /// Done by others, or by the sender's writer, between check and write.
    pub(super) during: Vec<Op>,
    pub(super) lands: Lands,
    /// Done between the write and the read-back.
    pub(super) after: Vec<Op>,
    pub(super) reply: Reply,
}

/// A write the server accepted and has not done yet.
pub(super) struct Flight {
    pub(super) id: usize,
    pub(super) path: String,
    pub(super) bytes: Vec<u8>,
    /// What the condition was checked against: content and revision.
    pub(super) checked: Option<Stored>,
    /// Lands after this many more calls; `None` waits for [`RaceWorld::others_done`].
    pub(super) calls: Option<usize>,
    /// How many operations there had been when it was sent.
    pub(super) acts: usize,
}

impl fmt::Debug for Flight {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "late write {} of {}", self.path, text(&self.bytes))
    }
}

/// The remote as the device of one round sees it.
pub(super) struct Racing<'a> {
    pub(super) race: &'a mut RaceWorld,
    /// The devices in the middle of a round, this one included.
    pub(super) busy: Vec<usize>,
}

impl Racing<'_> {
    fn found(&mut self, path: &str) -> Result<Option<Stored>, RemoteError> {
        match self.get(path) {
            Ok(found) => Ok(Some(found)),
            Err(SyncError::NotFound(_)) => Ok(None),
            Err(err) => Err(err),
        }
    }

    /// The promise of the WebDAV remote: the revision of the read-back, only if it is ours.
    /// Without it, the server's word: it can name the winner's revision to the loser.
    fn read_back(&mut self, path: &str, bytes: &[u8]) -> Result<String, RemoteError> {
        let trusting = !self.race.read_back;
        let found = self.found(path)?;
        let Some((_, rev)) = found.filter(|(now, _)| trusting || now == bytes) else {
            self.race.tally.refused += 1;
            return Err(SyncError::conflict(path));
        };
        Ok(rev)
    }
}

impl Remote for Racing<'_> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.race.call().list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.race.call().get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        if self.race.fates.is_empty() || (path == HEADER && self.race.headers == Headers::Format2) {
            self.race.call().put(path, bytes, expect)?;
            return self.read_back(path, bytes);
        }
        let checked = self.found(path)?;
        let rev = checked.as_ref().map(|(_, rev)| rev.as_str());
        let holds = match expect {
            Expect::Absent => rev.is_none(),
            Expect::Rev(known) => rev == Some(known.as_str()),
        };
        if !holds {
            return Err(SyncError::conflict(path));
        }
        let Some(fate) = self.race.fates.pop_front() else {
            return Err(SyncError::conflict(path));
        };
        let id = self.race.send(path, bytes, checked, fate.lands);
        self.race.acts(&fate.during, &self.busy);
        self.race.others_done(id);
        self.race.acts(&fate.after, &self.busy);
        match fate.reply {
            Reply::Answered => self.read_back(path, bytes),
            Reply::Cut => {
                self.race.tally.cuts += 1;
                Err(SyncError::Offline("cut before the read-back".to_owned()))
            },
            Reply::ReadBackFails => {
                self.race.tally.failed_read_backs += 1;
                self.found(path)?;
                Err(SyncError::Offline("the read-back failed".to_owned()))
            },
        }
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.race.call().delete(path, rev)
    }
}
