//! The live pins in memory, with two indexes: pins by map (forward) and by page (reverse).

use std::collections::{BTreeMap, BTreeSet};

use wa_domain::{PageId, Pin, PinId};

/// Live pins by id, indexed by map and by linked page; every change keeps the indexes equal
/// to the pins.
#[derive(Default)]
pub(crate) struct HeldPins {
    held: BTreeMap<PinId, Pin>,
    /// Pins of each map (forward).
    pub(crate) forward: BTreeMap<PageId, BTreeSet<PinId>>,
    /// Pins linking each page (reverse).
    pub(crate) reverse: BTreeMap<PageId, BTreeSet<PinId>>,
}

impl HeldPins {
    /// How many live pins are held.
    pub(crate) fn len(&self) -> usize {
        self.held.len()
    }

    /// The live pin `id`, if held.
    pub(crate) fn get(&self, id: PinId) -> Option<&Pin> {
        self.held.get(&id)
    }

    /// Every live pin, by id.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Pin> {
        self.held.values()
    }

    /// How many pins the map `map` holds.
    pub(crate) fn on_map(&self, map: PageId) -> usize {
        self.forward.get(&map).map_or(0, BTreeSet::len)
    }

    /// How many held pins are copies flagged `conflict`.
    pub(crate) fn conflicts(&self) -> usize {
        self.held.values().filter(|pin| pin.conflict).count()
    }

    /// Holds `pin`, replacing any pin with its id, and indexes it.
    pub(crate) fn insert(&mut self, pin: Pin) {
        self.remove(pin.id);
        link(&mut self.forward, pin.map, pin.id);
        link(&mut self.reverse, pin.page, pin.id);
        self.held.insert(pin.id, pin);
    }

    /// Stops holding the pin `id`; answers it if it was held.
    pub(crate) fn remove(&mut self, id: PinId) -> Option<Pin> {
        let pin = self.held.remove(&id)?;
        unlink(&mut self.forward, pin.map, id);
        unlink(&mut self.reverse, pin.page, id);
        Some(pin)
    }
}

/// Adds `id` under `key`.
fn link(index: &mut BTreeMap<PageId, BTreeSet<PinId>>, key: PageId, id: PinId) {
    index.entry(key).or_default().insert(id);
}

/// Removes `id` from under `key`, dropping the key once empty.
fn unlink(index: &mut BTreeMap<PageId, BTreeSet<PinId>>, key: PageId, id: PinId) {
    if let Some(ids) = index.get_mut(&key) {
        ids.remove(&id);
        if ids.is_empty() {
            index.remove(&key);
        }
    }
}
