//! The workspace's store: every change is stamped with its lineage (ADR 0013) and
//! encrypted into the vault folder at once.

use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;
use wa_domain::{
    DeviceState, Id, MarkRecord, Page, PageId, PageRecord, Pin, PinRecord, PinTombstone, Relation,
    RelationRecord, RelationTombstone, Snapshot, SnapshotRecord, SnapshotTombstone, Tombstone,
};
use wa_sync::lineage::{Dot, Lineage};
use wa_vault::{ObjectKind, Vault};
use wa_workspace::{Store, StoreError};
use zeroize::Zeroizing;

use crate::load::Object;
use head::{Head, Heads, Parent};

mod head;

/// A [`Store`] writing each record as one encrypted, atomically replaced file.
///
/// It owns the unlocked vault: dropping the workspace drops the keys. It also counts the
/// writes not synced yet, for the status chip.
pub(crate) struct VaultStore {
    vault: Arc<Vault>,
    pending: u32,
    heads: Heads,
    /// Whether a write is the version held, saved once more because its file was damaged.
    again: bool,
}

impl VaultStore {
    /// A store over `vault`, starting with `pending` unsynced writes.
    pub(crate) const fn new(vault: Arc<Vault>, pending: u32) -> Self {
        Self {
            vault,
            pending,
            heads: Heads::new(),
            again: false,
        }
    }

    /// The workspace now holds this version of `object`, read from disk.
    pub(crate) fn holds(&mut self, object: Object, lineage: Lineage) {
        let head = Head {
            lineage,
            ours: false,
        };
        self.heads.insert(object.key(), head);
    }

    /// `object` is there now in a version this app cannot read: nothing may write over it
    /// any more.
    pub(crate) fn cannot_read(&mut self, object: Object) {
        self.heads.remove(&object.key());
    }

    /// The objects the workspace holds whose file is gone.
    pub(crate) fn vanished(&self) -> Vec<Object> {
        head::vanished(&self.heads, &self.vault)
    }

    /// From now on, writes save the version held once more (`true`), or new ones (`false`).
    pub(crate) const fn write_again(&mut self, again: bool) {
        self.again = again;
    }

    /// The unlocked vault.
    pub(crate) fn vault(&self) -> &Vault {
        &self.vault
    }

    /// Another handle on the vault, for rebuilding the workspace around it.
    pub(crate) fn shared(&self) -> Arc<Vault> {
        Arc::clone(&self.vault)
    }

    /// Uses `vault`, the same vault with a header read again. No object changes with it.
    pub(crate) fn use_vault(&mut self, vault: Arc<Vault>) {
        self.vault = vault;
    }

    /// Writes not uploaded yet.
    pub(crate) const fn pending(&self) -> u32 {
        self.pending
    }

    /// Counts `files` writes made outside the store (an imported picture is two files), until
    /// a sync uploads them.
    pub(crate) const fn count_writes(&mut self, files: u32) {
        self.pending = self.pending.saturating_add(files);
    }

    /// Forgets `count` writes that a sync round uploaded.
    pub(crate) const fn synced(&mut self, count: u32) {
        self.pending = self.pending.saturating_sub(count);
    }

    fn put<K, T: Serialize>(
        &mut self,
        kind: ObjectKind,
        id: &Id<K>,
        record: &T,
        parent: Parent,
    ) -> Result<(), StoreError> {
        let failed = |_err| StoreError::Write("the record could not be stamped".to_owned());
        let key = Object {
            kind,
            id: *id.as_bytes(),
        }
        .key();
        if !self.heads.contains_key(&key) && self.vault.holds_file(kind, id) {
            return Err(StoreError::Write(
                "that file is there but could not be read, so it stays as it is".to_owned(),
            ));
        }
        let mut record = serde_json::to_value(record)
            .map_err(|_err| StoreError::Write("the record could not be encoded".to_owned()))?;
        if self.again
            && let Some(head) = self.heads.get(&key)
            && head.lineage.restore(&mut record).map_err(failed)?
        {
            return self.save(kind, id, &record);
        }
        let next = self.heads.get_mut(&key).and_then(|head| {
            core::mem::replace(&mut head.ours, false)
                .then(|| head.lineage.next())
                .flatten()
        });
        let next = next.filter(|_| parent == Parent::Held);
        let own = next.map_or_else(Dot::fresh, Ok).map_err(failed)?;
        let known = self.heads.get(&key).map(|it| &it.lineage);
        let built_on = known.filter(|_| parent == Parent::Held);
        let extra = known.map_or_default(|it| it.extra().clone());
        let lineage = Lineage::stamp_with(&mut record, built_on, own, &extra).map_err(failed)?;
        self.save(kind, id, &record)?;
        let head = Head {
            lineage,
            ours: true,
        };
        self.heads.insert(key, head);
        Ok(())
    }

    /// Encrypts `record` into the file of `id`, and counts the write.
    fn save<K>(&mut self, kind: ObjectKind, id: &Id<K>, record: &Value) -> Result<(), StoreError> {
        let json = serde_json::to_vec(record).map(Zeroizing::new);
        let json =
            json.map_err(|_err| StoreError::Write("the record could not be encoded".to_owned()))?;
        self.vault
            .write(kind, id, json.as_slice())
            .map_err(|err| StoreError::Write(err.to_string()))?;
        self.pending = self.pending.saturating_add(1);
        Ok(())
    }

    /// Stores a version set aside here as it is, with the lineage it came with. It counts as an
    /// unsynced write, as any write does.
    pub(crate) fn keep_version(
        &mut self,
        object: Object,
        plain: &[u8],
        lineage: Lineage,
    ) -> Result<(), StoreError> {
        let id = Id::<()>::from_bytes(object.id);
        self.vault
            .write(object.kind, &id, plain)
            .map_err(|err| StoreError::Write(err.to_string()))?;
        self.heads.insert(
            object.key(),
            Head {
                lineage,
                ours: false,
            },
        );
        self.pending = self.pending.saturating_add(1);
        Ok(())
    }
}

impl Store for VaultStore {
    fn put_page(&mut self, page: &Page) -> Result<(), StoreError> {
        let record = PageRecord::Live(Box::new(page.clone()));
        self.put(ObjectKind::Page, &page.id, &record, Parent::Held)
    }

    fn put_unrelated(&mut self, page: &Page) -> Result<(), StoreError> {
        let record = PageRecord::Live(Box::new(page.clone()));
        self.put(ObjectKind::Page, &page.id, &record, Parent::Unseen)
    }

    fn copy_id(&self, page: PageId, attempt: u32) -> Result<PageId, StoreError> {
        let object = Object {
            kind: ObjectKind::Page,
            id: *page.as_bytes(),
        };
        let held = self.heads.get(&object.key());
        held.and_then(|head| object.copy_id(&head.lineage, attempt))
            .ok_or_else(|| StoreError::Write("the version to keep is unknown".to_owned()))
    }

    fn put_tombstone(&mut self, tombstone: &Tombstone) -> Result<(), StoreError> {
        self.put(
            ObjectKind::Page,
            &tombstone.id,
            &PageRecord::Gone(Box::new(tombstone.clone())),
            Parent::Held,
        )
    }

    fn put_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), StoreError> {
        self.put(ObjectKind::Snapshot, &snapshot.id, snapshot, Parent::Held)
    }

    fn put_snapshot_tombstone(&mut self, tombstone: &SnapshotTombstone) -> Result<(), StoreError> {
        let record = SnapshotRecord::Gone(Box::new(tombstone.clone()));
        self.put(ObjectKind::Snapshot, &tombstone.id, &record, Parent::Held)
    }

    fn put_device(&mut self, device: &DeviceState) -> Result<(), StoreError> {
        self.put(ObjectKind::Device, &device.device, device, Parent::Held)
    }

    fn put_mark(&mut self, record: &MarkRecord) -> Result<(), StoreError> {
        self.put(ObjectKind::Mark, &record.id(), record, Parent::Held)
    }

    fn put_relation(&mut self, relation: &Relation) -> Result<(), StoreError> {
        let record = RelationRecord::Live(Box::new(relation.clone()));
        self.put(ObjectKind::Relation, &relation.id, &record, Parent::Held)
    }

    fn put_relation_tombstone(&mut self, tombstone: &RelationTombstone) -> Result<(), StoreError> {
        let record = RelationRecord::Gone(Box::new(tombstone.clone()));
        self.put(ObjectKind::Relation, &tombstone.id, &record, Parent::Held)
    }

    fn put_pin(&mut self, pin: &Pin) -> Result<(), StoreError> {
        let record = PinRecord::Live(Box::new(pin.clone()));
        self.put(ObjectKind::Pin, &pin.id, &record, Parent::Held)
    }

    fn put_pin_tombstone(&mut self, tombstone: &PinTombstone) -> Result<(), StoreError> {
        let record = PinRecord::Gone(Box::new(tombstone.clone()));
        self.put(ObjectKind::Pin, &tombstone.id, &record, Parent::Held)
    }
}
