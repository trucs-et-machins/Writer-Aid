//! The workspace: decrypted pages in memory, answering calls and persisting each change.

use serde_json::Value;
use wa_api::{ApiError, Request};
use wa_domain::{
    DeviceId, DeviceState, ImageId, Page, PageId, PageRecord, SnapshotId, SnapshotRecord, Timestamp,
};

use crate::ctx::Ctx;
use crate::cuts::Cuts;
use crate::loaded::Loaded;
use crate::marks::Marks;
use crate::pictures::PictureFact;
use crate::pins::Pins;
use crate::relations::Relations;
use crate::state::State;
use crate::store::{Store, StoreError};
use crate::{dispatch, hooks, rescue, seed};

/// The decrypted vault in memory: answers calls and writes every change to its [`Store`].
///
/// It never reads a clock or touches the disk: callers pass `now`, the store persists.
pub struct Workspace<S> {
    pub(crate) state: State,
    pub(crate) store: S,
}

impl<S: Store> Workspace<S> {
    /// Saves again, from memory, the object stored as `<folder>/<id>.wa`, because its file was
    /// damaged while the vault was open. False if the workspace holds nothing by that name.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn write_again(&mut self, folder: &str, id: [u8; 16]) -> Result<bool, StoreError> {
        rescue::write_again(&self.state, &mut self.store, folder, id)
    }

    /// Replaces what the app knows of the pictures (state and size); the bytes stay in the app.
    pub fn set_pictures(&mut self, pictures: impl IntoIterator<Item = (ImageId, PictureFact)>) {
        self.state.pictures = pictures.into_iter().collect();
    }

    /// How many pages name `image` as their map's picture. Trashed pages and conflict copies
    /// count: a picture is in use while any page of the vault names it (ADR 0029).
    #[must_use]
    pub fn picture_uses(&self, image: ImageId) -> usize {
        let maps = self.state.pages.values();
        maps.filter(|page| crate::calls::maps::image_of(page) == Some(image))
            .count()
    }

    /// The picture the map page `id` names, if it has one.
    #[must_use]
    pub fn map_picture(&self, id: PageId) -> Option<ImageId> {
        let page = self.state.pages.get(&id)?;
        crate::calls::maps::image_of(page)
    }

    /// The pictures of the maps a purge of page `id` takes: its own, and those of the trashed
    /// pages below it.
    #[must_use]
    pub fn pictures_purged_with(&self, id: PageId) -> Vec<ImageId> {
        crate::calls::organize::purged_with(&self.state, id)
            .into_iter()
            .filter_map(|member| self.map_picture(member))
            .collect()
    }

    /// Sets what the app knows of one picture; `None` forgets it.
    pub fn set_picture(&mut self, id: ImageId, fact: Option<PictureFact>) {
        match fact {
            Some(fact) => self.state.pictures.insert(id, fact),
            None => self.state.pictures.remove(&id),
        };
    }

    /// Opens what the vault held at unlock, for the device `me` called `device_name`.
    pub fn open(loaded: Loaded, me: DeviceId, device_name: String, store: S) -> Self {
        Self {
            state: State::load(loaded, me, device_name),
            store,
        }
    }

    /// Starts a new vault: starter templates and "My Book" › "Chapter 1" › "Scene 1".
    ///
    /// # Errors
    /// Fails if the store refuses a write or no randomness is available for ids.
    pub fn create_new(
        me: DeviceId,
        device_name: String,
        store: S,
        now: Timestamp,
    ) -> Result<Self, ApiError> {
        let mut workspace = Self::open(Loaded::default(), me, device_name, store);
        seed::starter(&mut workspace.cx(now))?;
        Ok(workspace)
    }

    /// The synthetic demo world, with stable ids (see [`crate::demo_page_id`]).
    ///
    /// Every page and both devices' states are written through `store`.
    ///
    /// # Errors
    /// Fails if the store refuses a write or no randomness is available.
    #[cfg(feature = "demo")]
    pub fn demo(store: S, now: Timestamp) -> Result<Self, ApiError> {
        let demo = crate::demo::build(now)?;
        let mut workspace = Self::open(Loaded::default(), demo.me, demo.name.clone(), store);
        crate::demo::write(&mut workspace.cx(now), demo)?;
        Ok(workspace)
    }

    /// Answers one call by its name; see `crates/api` for the shapes.
    ///
    /// # Errors
    /// [`ApiError::UnknownCall`] for calls the app answers itself, [`ApiError::NotFound`]
    /// or [`ApiError::Invalid`] for bad requests, [`ApiError::Storage`] when a write fails.
    pub fn handle(&mut self, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
        dispatch::handle(&mut self.cx(now), request)
    }

    /// Files a capture sealed while the vault was locked, as the page `id`, created at
    /// `sealed_at` (ADR 0030). Answers false and writes nothing if `id` was used before, so
    /// filing it again adds nothing.
    ///
    /// # Errors
    /// [`ApiError::Invalid`] for blank text; fails if the store refuses the write.
    pub fn file_sealed(
        &mut self,
        id: PageId,
        text: String,
        sealed_at: Timestamp,
    ) -> Result<bool, ApiError> {
        crate::calls::inbox::file_sealed(&mut self.cx(sealed_at), id, text)
    }

    /// Keeps a version that lost a conflict as the page `id`, right after the original.
    ///
    /// It gets the title "… (conflict copy)" and the tag `conflict`. Answers false and
    /// writes nothing if `id` was used before, so keeping a version again adds nothing.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn add_conflict_copy(
        &mut self,
        id: PageId,
        version: Page,
        now: Timestamp,
    ) -> Result<bool, ApiError> {
        hooks::copy_once(&mut self.cx(now), id, version)
    }

    /// The conflict copies that saves made since the last time this was asked.
    pub fn take_copies(&mut self) -> Vec<PageId> {
        core::mem::take(&mut self.state.copies)
    }

    /// Replaces the page `id` with a tombstone again, after it came back by mistake.
    ///
    /// # Errors
    /// Fails if the store refuses the write.
    pub fn bury(&mut self, id: PageId, now: Timestamp) -> Result<(), ApiError> {
        self.cx(now).purge(id)
    }

    /// Takes in a page version or deletion that sync already stored; writes nothing.
    pub fn apply_page(&mut self, record: PageRecord) {
        self.state.apply(record);
    }

    /// Takes in a snapshot or its marker that sync already stored; writes nothing.
    pub fn apply_snapshot(&mut self, record: SnapshotRecord) {
        match record {
            SnapshotRecord::Live(snapshot) => {
                self.state.snapshots.insert(snapshot.id, *snapshot);
            },
            SnapshotRecord::Gone(gone) => {
                self.state.snapshots.remove(&gone.id);
            },
        }
    }

    /// Drops a snapshot whose file can no longer be read here (damaged, or from a newer
    /// app); writes nothing, so that file is never written over.
    pub fn forget_snapshot(&mut self, id: SnapshotId) {
        self.state.snapshots.remove(&id);
    }

    /// Replaces every snapshot whose page is purged by its marker: those that arrived
    /// after the purge, or that a failed write left. Answers how many.
    ///
    /// # Errors
    /// Fails if the store refuses a write; the rest wait for the next call.
    pub fn purge_leftover_snapshots(&mut self, now: Timestamp) -> Result<usize, ApiError> {
        let mut cx = self.cx(now);
        let purged: std::collections::BTreeSet<PageId> =
            cx.state.tombstones.keys().copied().collect();
        cx.purge_snapshots(|page| purged.contains(&page))
    }

    /// Takes in a device's state that sync already stored; writes nothing.
    pub fn apply_device(&mut self, device: DeviceState) {
        self.state.devices.insert(device.device, device);
    }

    /// This device's state file and requests to lock, for the app (ADR 0020).
    pub const fn devices(&mut self) -> crate::devices::Devices<'_, S> {
        crate::devices::Devices { workspace: self }
    }

    /// The reading marks, for sync and the app (ADR 0019).
    pub const fn marks(&mut self) -> Marks<'_, S> {
        Marks { workspace: self }
    }

    /// The relationships, for sync and the app (ADR 0018).
    pub const fn relations(&mut self) -> Relations<'_, S> {
        Relations { workspace: self }
    }

    /// The pins of story maps, for sync and the app (ADR 0029).
    pub const fn pins(&mut self) -> Pins<'_, S> {
        Pins { workspace: self }
    }

    /// The darlings jar of this device, for the app (ADR 0037).
    pub const fn cuts(&mut self) -> Cuts<'_, S> {
        Cuts { workspace: self }
    }

    /// The store, for the app to inspect (pending uploads, for example).
    pub const fn store(&self) -> &S {
        &self.store
    }

    /// The store, mutably.
    pub const fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    pub(crate) fn cx(&mut self, now: Timestamp) -> Ctx<'_> {
        Ctx {
            state: &mut self.state,
            store: &mut self.store,
            now,
        }
    }
}
