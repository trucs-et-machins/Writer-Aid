//! The model's world with late writes, checked at every moment.

use std::collections::{BTreeSet, VecDeque};

use super::super::model::{DEVICES, Op, settle};
use super::super::model_remote::Watched;
use super::super::model_texts::{Placed, placed};
use super::super::model_world::World;
use super::devices::{Headers, destroys, stand_in, takes_from_a_device};
use super::displaced::Displaced;
use super::server::{Fate, Flight, Lands, Racing, Stored};
use super::tally::Tally;
use crate::layout::HEADER;
use crate::testkit::{GONE, Key, text};
use crate::{Remote as _, SyncError};

pub(super) struct RaceWorld {
    world: World,
    pub(super) read_back: bool,
    /// Whether `vault.json` is joined as in format 3. Only then its writes race: a race can
    /// cost a passphrase of format 2 (`limits.rs`).
    pub(super) headers: Headers,
    /// What the next puts of this step meet.
    pub(super) fates: VecDeque<Fate>,
    flights: Vec<Flight>,
    /// How many operations there were, those during a put included.
    acts: usize,
    /// Flights sent in this step have at least this id.
    step: usize,
    /// Texts a late write wrote over, until the remote has them again.
    displaced: Displaced,
    /// Every text, and every text on the remote, when last looked at.
    texts: BTreeSet<Placed>,
    published: BTreeSet<Placed>,
    pub(super) tally: Tally,
}

impl RaceWorld {
    pub(super) fn new(read_back: bool, headers: Headers) -> Self {
        let mut world = World::new();
        for device in &mut world.replicas {
            device.kept.format_3 = headers == Headers::Format3;
        }
        Self {
            world,
            headers,
            read_back,
            fates: VecDeque::new(),
            flights: Vec::new(),
            acts: 0,
            step: 0,
            displaced: Displaced::default(),
            texts: BTreeSet::new(),
            published: BTreeSet::new(),
            tally: Tally::default(),
        }
    }

    /// One operation of the model.
    pub(super) fn plain(&mut self, op: &Op) {
        self.step = self.tally.races;
        self.act(op, &[]);
        self.displaced.came_back(&self.world.edits, &self.published);
    }

    /// Edits, then a round of `device` whose puts meet `fates`.
    pub(super) fn race(&mut self, edits: &[Op], device: usize, fates: &[Fate]) {
        self.step = self.tally.races;
        self.acts(edits, &[]);
        self.fates.extend(fates.iter().cloned());
        self.act(&Op::Sync(device), &[]);
        self.fates.clear();
        self.tally.most_in_a_round = self.tally.most_in_a_round.max(self.tally.races - self.step);
        self.displaced.came_back(&self.world.edits, &self.published);
    }

    pub(super) fn acts(&mut self, ops: &[Op], busy: &[usize]) {
        for op in ops {
            self.check(&"the round so far");
            self.act(op, busy);
        }
    }

    /// Does `op`, while the devices of `busy` are in the middle of a round. Their writers
    /// can go on writing, but they cannot start another round.
    fn act(&mut self, op: &Op, busy: &[usize]) {
        self.acts += 1;
        if takes_from_a_device(op) {
            while let Some(id) = self.flights.first().map(|it| it.id) {
                self.land(id);
            }
        }
        if let Op::Sync(device) = *op {
            self.round(device, busy);
        } else if let Op::Locked(device) = *op {
            self.locked(device, busy);
        } else {
            self.world.perform(op);
        }
        if destroys(op) {
            self.look();
            self.displaced.destroyed(&self.world.edits, &self.texts);
        } else {
            self.check(op);
        }
    }

    /// A round without the key.
    fn locked(&mut self, device: usize, busy: &[usize]) {
        let key = self.world.replicas[device].kept.key;
        if key == Key::Open {
            self.world.replicas[device].kept.key = Key::Locked;
        }
        self.round(device, busy);
        self.world.replicas[device].kept.key = key;
    }

    /// A round of `device`, during which its files are looked at through a stand-in.
    fn round(&mut self, device: usize, busy: &[usize]) {
        if busy.contains(&device) {
            return;
        }
        let view = stand_in(&self.world.replicas[device]);
        let mut syncing = std::mem::replace(&mut self.world.replicas[device], view);
        let busy = [busy, &[device]].concat();
        let outermost = busy.len() == 1;
        let result = syncing.sync(&mut Racing { race: self, busy });
        self.world.replicas[device] = syncing;
        match result {
            Ok(_) | Err(SyncError::Offline(_) | SyncError::Conflict(_)) => {},
            Err(err) => panic!("sync failed: {err}"),
        }
        if outermost {
            self.world.remote.calls_left = None;
        }
        self.world.replicas[device].import();
    }

    /// The remote, for one more call: late writes that are due land first.
    pub(super) fn call(&mut self) -> &mut Watched {
        let mut due = Vec::new();
        for flight in &mut self.flights {
            match &mut flight.calls {
                Some(0) => due.push(flight.id),
                Some(calls) => *calls -= 1,
                None => {},
            }
        }
        for id in due {
            self.land(id);
        }
        &mut self.world.remote
    }

    /// Accepts a write that lands later; answers its number.
    pub(super) fn send(
        &mut self,
        path: &str,
        bytes: &[u8],
        checked: Option<Stored>,
        lands: Lands,
    ) -> usize {
        let id = self.tally.races;
        self.tally.races += 1;
        self.tally.headers += usize::from(path == HEADER);
        self.flights.push(Flight {
            id,
            path: path.to_owned(),
            bytes: bytes.to_vec(),
            checked,
            calls: lands.calls(),
            acts: self.acts,
        });
        id
    }

    /// The others are done: the write `id` lands, unless it did or takes some more calls.
    pub(super) fn others_done(&mut self, id: usize) {
        let waits = |it: &Flight| it.id == id && it.calls.is_none();
        if self.flights.iter().any(waits) {
            self.land(id);
        }
    }

    /// Does the write `id`, over whatever is there. It is late if anybody acted or wrote.
    fn land(&mut self, id: usize) {
        self.check(&"before a late write");
        let at = self.flights.iter().position(|it| it.id == id).unwrap();
        let late = self.flights.remove(at);
        let mut server = self.world.remote.inner.clone();
        server.heal();
        let now = server.get(&late.path).ok();
        let blind = now.as_ref().map(|(_, rev)| rev) != late.checked.as_ref().map(|(_, rev)| rev);
        self.tally.later += usize::from(id < self.step);
        self.world.remote.inner.store(&late.path, &late.bytes);
        if late.path == HEADER {
            self.tally.blind_headers += usize::from(blind);
        } else if let Some((now, _)) = now.filter(|_| blind || late.acts != self.acts) {
            self.tally.blind += usize::from(blind);
            self.displaced.add(placed(&late.path, &now));
        }
        self.check(&late);
    }

    /// No text is lost since the last look, and none left the remote, except one that a
    /// late write wrote over and that a device still holds.
    fn check(&mut self, after: &dyn std::fmt::Debug) {
        let (texts, published) = self.look();
        let edits = &self.world.edits;
        let lost = edits.lost(&texts, &self.texts);
        assert!(lost.is_none(), "{after:?} lost {lost:?}");
        self.displaced.follow(edits, &texts, &self.texts);
        let excused = self.displaced.and(&self.published);
        let gone = edits.lost(&published, &excused);
        assert!(gone.is_none(), "{after:?} took {gone:?} off the remote");
        let missing = self.displaced.lost(edits, &self.texts);
        assert!(missing.is_none(), "{after:?}: no device holds {missing:?}");
    }

    /// Looks at every text again; answers what was there before.
    fn look(&mut self) -> (BTreeSet<Placed>, BTreeSet<Placed>) {
        let texts = std::mem::replace(&mut self.texts, self.world.texts());
        let published = std::mem::replace(&mut self.published, self.world.published());
        (texts, published)
    }

    /// Lands every late write, settles, and wants every displaced text back on the remote.
    pub(super) fn finish(mut self) -> Tally {
        self.world.remote.heal();
        let purged = self.world.purged();
        for device in (0..DEVICES).cycle().take(DEVICES * 60) {
            if self.flights.is_empty() {
                break;
            }
            self.plain(&Op::Sync(device));
            self.plain(&Op::Open(device));
        }
        assert!(self.flights.is_empty(), "every write landed");
        settle(&mut self.world);
        let (texts, edits) = (self.look().0, &self.world.edits);
        self.displaced.follow(edits, &texts, &self.texts);
        let lost = self.displaced.lost(edits, &self.published);
        assert!(lost.is_none(), "{lost:?} never came back");
        for path in purged {
            let there = self.world.remote.inner.content(&path).map(text);
            assert!(there.is_some_and(|it| it.starts_with(GONE)), "{path} back");
        }
        self.tally
    }
}
