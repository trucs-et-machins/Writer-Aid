//! The open vault: its decrypted workspace and its open conflict copies.

use std::collections::BTreeSet;
use std::sync::Arc;

use wa_api::ApiError;
use wa_domain::{Id, Page, PageId, PageRecord, Timestamp};
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Workspace;

use super::{Inner, Session};
use crate::attachments::queue::PurgeQueue;
use crate::attachments::{self, Records};
use crate::error::AppError;
use crate::files::DeviceInfo;
use crate::load::{self, Object, Read};
use crate::store::VaultStore;

/// Tag the workspace puts on every conflict copy.
const CONFLICT_TAG: &str = "conflict";

/// The open vault. Dropping it drops the vault keys: that is locking.
pub(crate) struct Unlocked {
    /// Pages, snapshots and device states; owns the vault through its store.
    pub(crate) workspace: Workspace<VaultStore>,
    /// Conflict copies not dealt with yet.
    pub(crate) conflicts: BTreeSet<PageId>,
    /// Versions in `local/conflicts/` that could not be read.
    pub(crate) unreadable: u32,
    /// Which requests to lock came before this session opened (ADR 0020).
    pub(crate) floor: super::obey::Floor,
    /// Vault files that could not be read: damaged, or from a newer app. They are never
    /// written by an edit.
    unread: BTreeSet<(&'static str, [u8; 16])>,
    /// Image carries run since this unlock (ADR 0027): once one has run, a pending image
    /// waits for the next unlock.
    pub(crate) image_passes: u32,
    /// Picture metadata read at unlock and kept up to date by sync; gone with the vault at lock.
    pub(crate) images: Records,
    /// The picture picked last, held in memory until a new pick, a lock or an import (ADR 0028).
    pub(crate) picked: Option<super::picked::Picked>,
    /// Pictures waiting to be purged, kept in a device-local file (ADR 0027).
    pub(crate) purges: PurgeQueue,
}

impl Unlocked {
    /// Reads the whole vault and opens the workspace as `device`.
    pub(crate) fn load(
        vault: Arc<Vault>,
        device: &DeviceInfo,
        pending: u32,
    ) -> Result<Self, AppError> {
        let load::All {
            loaded,
            lineages,
            skipped,
        } = load::load_all(&vault)?;
        if !skipped.is_empty() {
            log::warn!("{} vault files could not be read", skipped.len());
        }
        log::info!(
            "vault read: {} pages, {} snapshots, {} devices, {} relationships, {} marks",
            loaded.pages.len(),
            loaded.snapshots.len(),
            loaded.devices.len(),
            loaded.relations.len(),
            loaded.marks.len()
        );
        let conflicts = loaded
            .pages
            .iter()
            .filter(|page| is_open_conflict(page))
            .map(|page| page.id)
            .collect();
        let generation = (vault.vault_id(), vault.format() == wa_vault::Format::V3);
        let images = attachments::read_records(&vault);
        log::info!(
            "picture records read: {}, {} files not read",
            images.len(),
            images.unreadable_count()
        );
        let emptied = attachments::purge::finish(&vault, &images);
        let mut store = VaultStore::new(vault, pending.saturating_add(emptied));
        for (object, lineage) in lineages {
            store.holds(object, lineage);
        }
        let mut workspace = Workspace::open(loaded, device.id, device.name.clone(), store);
        workspace.devices().set_vault(generation.0, generation.1);
        let floor = super::obey::Floor::at_unlock(&mut workspace);
        let mut open = Self {
            workspace,
            conflicts,
            unreadable: 0,
            floor,
            unread: skipped.into_iter().map(Object::key).collect(),
            image_passes: 0,
            images,
            picked: None,
            purges: PurgeQueue::default(),
        };
        open.publish_pictures();
        Ok(open)
    }

    /// Hands the workspace what the picture records say (state and size); no blob is opened.
    /// After a re-key the follower moves to the new generation only at unlock, which reads
    /// everything again.
    pub(crate) fn publish_pictures(&mut self) {
        let facts = attachments::facts(self.workspace.store().vault(), &self.images);
        self.workspace.set_pictures(facts);
    }

    /// Hands the workspace the state of picture `id` alone, the one a sync or an import changed.
    pub(crate) fn publish_picture(&mut self, id: [u8; 16]) {
        let fact = attachments::fact_of(self.workspace.store().vault(), &self.images, &id);
        self.workspace.set_picture(Id::from_bytes(id), fact);
    }

    /// Counts a carry pass. When `written` images went into the vault, the picture records are
    /// read again, so the open session holds them without a new unlock.
    pub(crate) fn pass_done(&mut self, written: u32, rewritten: &BTreeSet<[u8; 16]>) {
        self.image_passes = self.image_passes.saturating_add(1);
        if written > 0 {
            let mut fresh = attachments::read_records(self.vault());
            fresh.keep_damage(&self.images, rewritten);
            self.images = fresh;
            self.publish_pictures();
        }
    }

    /// The unlocked vault.
    pub(crate) fn vault(&self) -> &Vault {
        self.workspace.store().vault()
    }

    /// How many files of any kind could not be read.
    pub(crate) fn unreadable_files(&self) -> u32 {
        let files = u32::try_from(self.unread.len()).unwrap_or(u32::MAX);
        self.unreadable.saturating_add(files)
    }

    /// Reads one object again and folds it into the workspace; false if it was unreadable.
    pub(crate) fn fold(&mut self, object: Object) -> bool {
        let vault = self.workspace.store().shared();
        let read = match object.kind {
            ObjectKind::Attachment => {
                let readable = self.images.refresh(&vault, object.id);
                self.publish_picture(object.id);
                return readable;
            },
            ObjectKind::Page => load::fold_one(&vault, object, |record: PageRecord| {
                if let PageRecord::Live(page) = &record
                    && is_open_conflict(page)
                {
                    self.conflicts.insert(page.id);
                }
                self.workspace.apply_page(record);
            }),
            ObjectKind::Snapshot => load::fold_one(&vault, object, |snapshot| {
                self.workspace.apply_snapshot(snapshot);
            }),
            ObjectKind::Device => load::fold_one(&vault, object, |device| {
                self.workspace.apply_device(device);
            }),
            ObjectKind::Mark => load::fold_one(&vault, object, |mark| {
                self.workspace.marks().apply(mark);
            }),
            ObjectKind::Relation => load::fold_one(&vault, object, |record| {
                self.workspace.relations().apply(record);
            }),
            ObjectKind::Pin => load::fold_pin(&vault, object, |it| self.workspace.pins().apply(it)),
            ObjectKind::Blob => {
                self.images.clear_damaged(object.id);
                self.publish_picture(object.id);
                Read::Absent
            },
            ObjectKind::Secret => Read::Absent,
        };
        match read {
            Read::Found(lineage) => {
                self.unread.remove(&object.key());
                self.workspace.store_mut().holds(object, lineage);
                true
            },
            Read::Absent => true,
            Read::Newer | Read::Unreadable => {
                self.unread.insert(object.key());
                self.workspace.store_mut().cannot_read(object);
                self.forget(object);
                false
            },
        }
    }

    /// Drops what the workspace held for an object that cannot be read now.
    fn forget(&mut self, object: Object) {
        match object.kind {
            ObjectKind::Snapshot => {
                self.workspace.forget_snapshot(Id::from_bytes(object.id));
            },
            ObjectKind::Mark => self.workspace.marks().forget(Id::from_bytes(object.id)),
            ObjectKind::Relation => {
                self.workspace.relations().forget(Id::from_bytes(object.id));
            },
            ObjectKind::Attachment => {
                self.images.forget(object.id);
                self.publish_picture(object.id);
            },
            ObjectKind::Pin => self.workspace.pins().forget(Id::from_bytes(object.id)),
            ObjectKind::Page | ObjectKind::Device | ObjectKind::Secret | ObjectKind::Blob => {},
        }
    }
}

/// Runs `work` on the open vault, then keeps the conflict copies it made and, when it wrote,
/// the time of the write, so that sync sends it soon. The caller holds the session lock.
///
/// # Errors
/// [`ApiError::Locked`] or [`ApiError::NoVault`] with no open vault, or those of `work`.
pub(crate) fn on_vault<T>(
    inner: &mut Inner,
    now: Timestamp,
    work: impl FnOnce(&mut Unlocked) -> Result<T, ApiError>,
) -> Result<T, ApiError> {
    let unlocked = match &mut inner.session {
        Session::Unlocked(unlocked) => unlocked,
        Session::Locked => return Err(ApiError::Locked),
        Session::NoVault => return Err(ApiError::NoVault),
    };
    let before = unlocked.workspace.store().pending();
    let done = work(unlocked);
    let copies = unlocked.workspace.take_copies();
    unlocked.conflicts.extend(copies);
    if unlocked.workspace.store().pending() != before {
        inner.sync.last_write = Some(now);
    }
    done
}

/// Whether `page` is a conflict copy nobody has dealt with yet.
pub(crate) fn is_open_conflict(page: &Page) -> bool {
    page.meta.trashed.is_none() && page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}
