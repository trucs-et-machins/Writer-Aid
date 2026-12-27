//! What the store knows of the version of an object it holds, and of what a write is built on.

use std::collections::BTreeMap;

use wa_domain::Id;
use wa_sync::lineage::Lineage;
use wa_vault::Vault;

use crate::load::Object;

/// The version held of each object, by folder and id.
pub(super) type Heads = BTreeMap<(&'static str, [u8; 16]), Head>;

/// The version of an object that the workspace holds in memory.
pub(super) struct Head {
    pub(super) lineage: Lineage,
    /// Whether this store wrote it and nothing touched it since. Only then may the next
    /// write go on with its chain; never after a restart, a download or a failed write.
    pub(super) ours: bool,
}

/// What a write is built on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Parent {
    /// The version the workspace holds.
    Held,
    /// Nothing: its writer had not seen the version it replaces, which is kept as a copy.
    Unseen,
}

/// The objects of `heads` whose file is gone from `vault`.
pub(super) fn vanished(heads: &Heads, vault: &Vault) -> Vec<Object> {
    let held = heads.keys();
    held.filter_map(|(folder, id)| Object::of(folder, *id))
        .filter(|it| !vault.holds_file(it.kind, &Id::<()>::from_bytes(it.id)))
        .collect()
}
