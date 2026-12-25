//! The pins of the open vault: saved, removed, taken in from sync, and swept with purged
//! pages (ADR 0029, rules as ADR 0018 for relationships). Nothing here reads a clock.

mod cascade;
mod held;
mod rules;

use core::fmt;
use std::collections::BTreeSet;

use wa_api::ApiError;
use wa_domain::{PageId, Pin, PinId, PinRecord, Timestamp};

pub(crate) use cascade::purge_pins;
pub(crate) use held::HeldPins;
pub use rules::PinDraft;
#[cfg(test)]
pub(crate) use rules::draft_of;
pub(crate) use rules::{page_gone, remove as remove_pin, save as save_pin, shown};

use crate::store::Store;
use crate::workspace::Workspace;

/// The pins of a workspace; from [`Workspace::pins`].
pub struct Pins<'a, S> {
    pub(crate) workspace: &'a mut Workspace<S>,
}

impl<S> fmt::Debug for Pins<'_, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let count = self.workspace.state.pins.len();
        f.debug_struct("Pins").field("count", &count).finish()
    }
}

impl<S: Store> Pins<'_, S> {
    /// Takes in a pin or its marker that sync already stored; writes nothing.
    pub fn apply(&mut self, record: PinRecord) {
        match record {
            PinRecord::Live(pin) => self.workspace.state.pins.insert(*pin),
            PinRecord::Gone(gone) => {
                self.workspace.state.pins.remove(gone.id);
            },
        }
    }

    /// Drops a pin whose file can no longer be read here; writes nothing.
    pub fn forget(&mut self, id: PinId) {
        self.workspace.state.pins.remove(id);
    }

    /// The live pin `id`, if held.
    pub fn get(&self, id: PinId) -> Option<&Pin> {
        self.workspace.state.pins.get(id)
    }

    /// Whether the pin `id` is shown: its map is a live map and its page is not in the trash.
    pub fn shown(&self, id: PinId) -> bool {
        self.get(id)
            .is_some_and(|pin| shown(&self.workspace.state, pin))
    }

    /// The pins of `map`, as a set of ids.
    pub fn on_map(&self, map: PageId) -> BTreeSet<PinId> {
        self.workspace
            .state
            .pins
            .forward
            .get(&map)
            .cloned()
            .unwrap_or_default()
    }

    /// How many held pins are copies flagged `conflict`.
    pub fn flagged(&self) -> usize {
        self.workspace.state.pins.conflicts()
    }

    /// How many shown pins are copies flagged `conflict`: those the writer can settle.
    pub fn open_conflicts(&self) -> usize {
        let state = &self.workspace.state;
        state
            .pins
            .all()
            .filter(|pin| pin.conflict && shown(state, pin))
            .count()
    }

    /// Keeps `version`, which lost a conflict, as the pin `id`, flagged as a conflict copy.
    /// Answers false and writes nothing if `id` is taken.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn add_copy(&mut self, id: PinId, version: Pin, now: Timestamp) -> Result<bool, ApiError> {
        if self.workspace.state.pins.get(id).is_some() {
            return Ok(false);
        }
        let copy = Pin {
            id,
            conflict: true,
            created: now,
            updated: now,
            ..version
        };
        self.workspace.cx(now).put_pin(copy)?;
        Ok(true)
    }

    /// Writes the marker of `id` again, after a live version came back over it.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn bury(&mut self, id: PinId, now: Timestamp) -> Result<(), ApiError> {
        self.workspace.cx(now).remove_pin(id)
    }

    /// Adds a pin (`id` is `None`), or changes the pin `id` when `base` is the draft the writer
    /// started from. Answers the saved pin's id.
    ///
    /// # Errors
    /// Refusals as [`ApiError::Pin`], [`ApiError::Conflict`] for a stale base, `NotFound`, or
    /// a store failure; memory changes only once the store accepted the write.
    pub fn save(
        &mut self,
        draft: PinDraft,
        id: Option<PinId>,
        base: Option<&PinDraft>,
        now: Timestamp,
    ) -> Result<PinId, ApiError> {
        rules::save(&mut self.workspace.cx(now), draft, id, base)
    }

    /// Removes the pin `id`, writing its marker, if it still is what `base` says.
    ///
    /// # Errors
    /// `NotFound` for an unknown pin, [`ApiError::Conflict`] for a stale base; a store failure
    /// leaves the pin in place.
    pub fn remove(&mut self, id: PinId, base: &PinDraft, now: Timestamp) -> Result<(), ApiError> {
        rules::remove(&mut self.workspace.cx(now), id, base)
    }

    /// Replaces every pin of a purged page or map by its marker, and every pin that arrived
    /// after such a purge; answers how many. Copies flagged `conflict` of a purged page stay.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the rest wait for the next call.
    pub fn sweep(&mut self, now: Timestamp) -> Result<usize, ApiError> {
        let mut cx = self.workspace.cx(now);
        let purged: BTreeSet<PageId> = cx.state.tombstones.keys().copied().collect();
        purge_pins(&mut cx, |page| purged.contains(&page))
    }
}
