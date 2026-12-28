//! [`MemoryStore`]: everything in memory, for tests and the browser demo.

use core::fmt;
use core::hash::{Hash as _, Hasher as _};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;

use wa_domain::{
    Cut, CutDays, CutId, DeviceId, DeviceState, MarkId, MarkRecord, Page, PageId, Pin, PinId,
    PinTombstone, Relation, RelationId, RelationTombstone, Snapshot, SnapshotId, SnapshotTombstone,
    Tombstone,
};

use super::{Store, StoreError};
use crate::loaded::Loaded;

/// A [`Store`] keeping the latest version of everything in memory, for tests and the demo.
#[derive(Default)]
pub struct MemoryStore {
    /// Latest version of each page that is not purged.
    pub pages: BTreeMap<PageId, Page>,
    /// Markers of purged pages.
    pub tombstones: BTreeMap<PageId, Tombstone>,
    /// Every snapshot that is not replaced by its marker.
    pub snapshots: BTreeMap<SnapshotId, Snapshot>,
    /// Markers of snapshots whose page was purged.
    pub snapshot_tombstones: BTreeMap<SnapshotId, SnapshotTombstone>,
    /// Latest state of each device.
    pub devices: BTreeMap<DeviceId, DeviceState>,
    /// Every reading mark, or the marker of its deletion.
    pub marks: BTreeMap<MarkId, MarkRecord>,
    /// Marks whose writes fail, to exercise a purge whose marker cannot be written.
    pub refuse_marks: BTreeSet<MarkId>,
    /// Relationships that are not removed.
    pub relations: BTreeMap<RelationId, Relation>,
    /// Markers of removed relationships.
    pub relation_tombstones: BTreeMap<RelationId, RelationTombstone>,
    /// Pins that are not removed.
    pub pins: BTreeMap<PinId, Pin>,
    /// Markers of removed pins.
    pub pin_tombstones: BTreeMap<PinId, PinTombstone>,
    /// Pins whose writes this store refuses, to exercise a failed save or removal.
    pub refuse_pins: BTreeSet<PinId>,
    /// Number of files written so far.
    pub writes: usize,
    /// When `true`, every write fails, to exercise error paths.
    pub refuse: bool,
    /// Snapshots whose file this store refuses to write, like one the app cannot read.
    pub refuse_snapshots: BTreeSet<SnapshotId>,
    /// Relationships whose marker this store refuses to write.
    pub refuse_relations: BTreeSet<RelationId>,
    /// The cuts of the jar.
    pub cuts: BTreeMap<CutId, Cut>,
    /// The jar's count of days.
    pub cut_days: Option<CutDays>,
    /// When `true`, the jar cannot be written.
    pub refuse_cuts: bool,
    /// How many more writes succeed; `None` for all of them.
    pub accept_only: Option<usize>,
}

impl MemoryStore {
    /// What a later unlock would read back.
    pub fn loaded(&self) -> Loaded {
        Loaded {
            pages: self.pages.values().cloned().collect(),
            tombstones: self.tombstones.values().cloned().collect(),
            snapshots: self.snapshots.values().cloned().collect(),
            devices: self.devices.values().cloned().collect(),
            marks: self.marks.values().cloned().collect(),
            relations: self.relations.values().cloned().collect(),
            pins: self.pins.values().cloned().collect(),
        }
    }

    fn accept(&mut self) -> Result<(), StoreError> {
        let full = self.accept_only == Some(0);
        self.accept_only = self.accept_only.map(|left| left.saturating_sub(1));
        if self.refuse || full {
            return Err(StoreError::Write(
                "this memory store refuses writes".to_owned(),
            ));
        }
        self.writes = self.writes.saturating_add(1);
        Ok(())
    }

    fn accept_cut(&mut self) -> Result<(), StoreError> {
        if self.refuse_cuts {
            return Err(StoreError::Write("the jar is refused".to_owned()));
        }
        self.accept()
    }
}

impl Store for MemoryStore {
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError> {
        self.accept()?;
        self.tombstones.remove(&page.id);
        self.pages.insert(page.id, page.clone());
        Ok(())
    }

    fn put_unrelated(&mut self, page: &Page) -> Result<(), StoreError> {
        self.put_page(page)
    }

    fn copy_id(&self, page: PageId, attempt: u32) -> Result<PageId, StoreError> {
        let held = self.pages.get(&page);
        let held = held.ok_or_else(|| StoreError::Write("no such page".to_owned()))?;
        let half = |salt: u8| {
            let mut hasher = DefaultHasher::new();
            (salt, page.as_bytes(), &held.body, attempt).hash(&mut hasher);
            format!("{:?}", held.meta).hash(&mut hasher);
            u128::from(hasher.finish())
        };
        let id = (half(0) << 64_u32) | half(1);
        Ok(PageId::from_bytes(id.to_be_bytes()))
    }

    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError> {
        self.accept()?;
        self.pages.remove(&tombstone.id);
        self.tombstones.insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError> {
        self.accept()?;
        self.snapshots.insert(snapshot.id, snapshot.clone());
        Ok(())
    }

    fn put_snapshot_tombstone(&mut self, tombstone: &SnapshotTombstone) -> Result<(), StoreError> {
        if self.refuse_snapshots.contains(&tombstone.id) {
            return Err(StoreError::Write(
                "this snapshot file is refused".to_owned(),
            ));
        }
        self.accept()?;
        self.snapshots.remove(&tombstone.id);
        self.snapshot_tombstones
            .insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError> {
        self.accept()?;
        self.devices.insert(device.device, device.clone());
        Ok(())
    }

    fn put_mark(&mut self, record: &MarkRecord) -> Result<(), StoreError> {
        if self.refuse_marks.contains(&record.id()) {
            return Err(StoreError::Write("this mark file is refused".to_owned()));
        }
        self.accept()?;
        self.marks.insert(record.id(), record.clone());
        Ok(())
    }

    fn put_relation(&mut self, relation: &Relation) -> Result<(), StoreError> {
        self.accept()?;
        self.relation_tombstones.remove(&relation.id);
        self.relations.insert(relation.id, relation.clone());
        Ok(())
    }

    fn put_pin(&mut self, pin: &Pin) -> Result<(), StoreError> {
        if self.refuse_pins.contains(&pin.id) {
            return Err(StoreError::Write("this pin file is refused".to_owned()));
        }
        self.accept()?;
        self.pin_tombstones.remove(&pin.id);
        self.pins.insert(pin.id, pin.clone());
        Ok(())
    }

    fn put_pin_tombstone(&mut self, tombstone: &PinTombstone) -> Result<(), StoreError> {
        if self.refuse_pins.contains(&tombstone.id) {
            return Err(StoreError::Write("this pin file is refused".to_owned()));
        }
        self.accept()?;
        self.pins.remove(&tombstone.id);
        self.pin_tombstones.insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_relation_tombstone(&mut self, tombstone: &RelationTombstone) -> Result<(), StoreError> {
        if self.refuse_relations.contains(&tombstone.id) {
            return Err(StoreError::Write(
                "this relationship file is refused".to_owned(),
            ));
        }
        self.accept()?;
        self.relations.remove(&tombstone.id);
        self.relation_tombstones
            .insert(tombstone.id, tombstone.clone());
        Ok(())
    }

    fn put_cut(&mut self, cut: &Cut) -> Result<(), StoreError> {
        self.accept_cut()?;
        self.cuts.insert(cut.id, cut.clone());
        Ok(())
    }

    fn drop_cut(&mut self, id: CutId) -> Result<(), StoreError> {
        self.accept_cut()?;
        self.cuts.remove(&id);
        Ok(())
    }

    fn clear_cuts(&mut self) -> Result<(), StoreError> {
        self.accept_cut().map(|()| self.cuts.clear())
    }

    fn put_cut_days(&mut self, days: &CutDays) -> Result<(), StoreError> {
        self.accept_cut()
            .map(|()| self.cut_days = Some(days.clone()))
    }
}

impl fmt::Debug for MemoryStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MemoryStore")
            .field("pages", &self.pages.len())
            .field("tombstones", &self.tombstones.len())
            .field("snapshots", &self.snapshots.len())
            .field("snapshot_tombstones", &self.snapshot_tombstones.len())
            .field("devices", &self.devices.len())
            .field("marks", &self.marks.len())
            .field("relations", &self.relations.len())
            .field("relation_tombstones", &self.relation_tombstones.len())
            .field("writes", &self.writes)
            .field("refuse", &self.refuse)
            .field("refuse_snapshots", &self.refuse_snapshots.len())
            .field("refuse_relations", &self.refuse_relations.len())
            .field("refuse_marks", &self.refuse_marks.len())
            .field("pins", &self.pins.len())
            .field("pin_tombstones", &self.pin_tombstones.len())
            .field("refuse_pins", &self.refuse_pins.len())
            .field("cuts", &self.cuts.len())
            .field("cut_days", &self.cut_days.is_some())
            .field("refuse_cuts", &self.refuse_cuts)
            .field("accept_only", &self.accept_only)
            .finish()
    }
}
