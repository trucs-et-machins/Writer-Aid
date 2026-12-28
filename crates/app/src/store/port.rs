//! What the workspace asks the store for: each record as its file of the vault, and the cuts of
//! the darlings jar as files of this device (ADR 0037), which are not counted as unsynced.

use wa_domain::{
    Cut, CutDays, CutId, DeviceState, MarkRecord, Page, PageId, PageRecord, Pin, PinRecord,
    PinTombstone, Relation, RelationRecord, RelationTombstone, Snapshot, SnapshotRecord,
    SnapshotTombstone, Tombstone,
};
use wa_vault::ObjectKind;
use wa_workspace::{Store, StoreError};

use super::VaultStore;
use super::head::Parent;
use crate::load::Object;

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

    fn put_cut(&mut self, cut: &Cut) -> Result<(), StoreError> {
        let jar = self.shelves.first().ok_or_else(no_jar)?;
        jar.write(&self.vault, cut).map_err(|err| refused(&err))
    }

    fn drop_cut(&mut self, id: CutId) -> Result<(), StoreError> {
        for shelf in &self.shelves {
            shelf.remove(id).map_err(|err| refused(&err))?;
        }
        Ok(())
    }

    fn clear_cuts(&mut self) -> Result<(), StoreError> {
        for shelf in &self.shelves {
            shelf.clear().map_err(|err| refused(&err))?;
        }
        Ok(())
    }

    fn put_cut_days(&mut self, days: &CutDays) -> Result<(), StoreError> {
        let jar = self.shelves.first().ok_or_else(no_jar)?;
        jar.write_days(&self.vault, days)
            .map_err(|err| refused(&err))
    }
}

fn no_jar() -> StoreError {
    StoreError::Write("the jar is not open".to_owned())
}

/// A failed write or deletion in the jar; its errors never hold writing.
fn refused(err: &impl ToString) -> StoreError {
    StoreError::Write(err.to_string())
}
