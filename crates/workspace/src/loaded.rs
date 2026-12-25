//! What an unlock hands the workspace.

use core::fmt;

use wa_domain::{DeviceState, MarkRecord, Page, Pin, Relation, Snapshot, Tombstone};

/// Everything read from the vault at unlock, already decrypted.
#[derive(Clone, Default)]
pub struct Loaded {
    /// Pages, trashed ones included.
    pub pages: Vec<Page>,
    /// Markers of purged pages; a page that has one is dropped.
    pub tombstones: Vec<Tombstone>,
    /// Every snapshot.
    pub snapshots: Vec<Snapshot>,
    /// Every device's state.
    pub devices: Vec<DeviceState>,
    /// Every reading mark, and markers of deleted ones.
    pub marks: Vec<MarkRecord>,
    /// Live relationships; removed ones are left out.
    pub relations: Vec<Relation>,
    /// Live pins; removed ones are left out (ADR 0029).
    pub pins: Vec<Pin>,
}

impl fmt::Debug for Loaded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loaded")
            .field("pages", &self.pages.len())
            .field("tombstones", &self.tombstones.len())
            .field("snapshots", &self.snapshots.len())
            .field("devices", &self.devices.len())
            .field("marks", &self.marks.len())
            .field("relations", &self.relations.len())
            .field("pins", &self.pins.len())
            .finish()
    }
}
