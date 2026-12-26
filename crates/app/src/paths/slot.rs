//! The slots of the data folder, one per key generation this device held (ADR 0020).

use std::path::{Path, PathBuf};

use wa_domain::VaultId;
use wa_vault::{Format, HEADER_FILE, Header, Vault};

use super::Paths;

/// The folder of the data folder one key generation lives in (ADR 0014, 0020).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    /// `v2/`: format 2.
    V2,
    /// `v3/`: the first format 3 generation this device used.
    V3,
    /// `v3/<vault id>/`: a later one.
    Later(VaultId),
}

impl Paths {
    /// The note in this slot that its generation lost to another re-key: the older
    /// generation its writes were sealed under (ADR 0026).
    pub(crate) fn lost(&self) -> PathBuf {
        self.local().join("lost.json")
    }
}

/// [`Paths::older`] of `paths`.
pub(super) fn older(paths: &Paths) -> Vec<Paths> {
    let current = paths.slot();
    let Ok(ours) = Vault::read_header(&paths.vault()) else {
        return Vec::new();
    };
    if current == Slot::V2 {
        return Vec::new();
    }
    let mut slots: Vec<Slot> = later_slots(&paths.root().join(wa_sync::FORMAT3_DIR));
    slots.extend([Slot::V3, Slot::V2]);
    let before = |h: &Header| ours.follows(h.vault_id(), h.key_check());
    slots
        .into_iter()
        .filter(|slot| *slot != current)
        .map(|slot| paths.at(slot))
        .filter(|older| header(older).is_some_and(|h| before(&h)))
        .collect()
}

/// [`Paths::holding`] of `paths`.
pub(super) fn holding(paths: &Paths, id: VaultId) -> Option<Paths> {
    let mut all = vec![paths.at(paths.slot())];
    all.extend(older(paths));
    all.into_iter()
        .find(|slot| header(slot).is_some_and(|h| h.vault_id() == id))
}

/// [`Paths::next`] of `paths`. A slot marked as lost was left for the winner already.
pub(super) fn next(paths: &Paths) -> Option<(Paths, Header)> {
    let ours = Vault::read_header(&paths.vault()).ok()?;
    let ancestors: Vec<Header> = older(paths).iter().filter_map(header).collect();
    let after = |theirs: &Header| {
        let line = |h: &Header| theirs.follows(h.vault_id(), h.key_check());
        let newer = theirs.vault_id() != ours.vault_id() && !line_of(&ours, theirs);
        newer && (line(&ours) || ancestors.iter().any(line))
    };
    later_slots(&paths.root().join(wa_sync::FORMAT3_DIR))
        .into_iter()
        .map(|slot| paths.at(slot))
        .filter(|slot| !slot.lost().is_file())
        .find_map(|slot| {
            let theirs = header(&slot)?;
            (theirs.format() == Format::V3 && after(&theirs)).then_some((slot, theirs))
        })
}

/// Whether `theirs` is an older generation of `ours`.
fn line_of(ours: &Header, theirs: &Header) -> bool {
    ours.follows(theirs.vault_id(), theirs.key_check())
}

/// The header of the vault in `paths`' slot, if one is readable there.
fn header(paths: &Paths) -> Option<Header> {
    let dir = paths.vault();
    if !dir.join(HEADER_FILE).is_file() {
        return None;
    }
    Vault::read_header(&dir).ok()
}

/// The later generations' slots in `v3/`, newest first by their headers' creation.
fn later_slots(v3: &Path) -> Vec<Slot> {
    let Ok(entries) = std::fs::read_dir(v3) else {
        return Vec::new();
    };
    let mut found: Vec<(i64, Slot)> = entries
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let id = VaultId::parse(&name).ok()?;
            let header = Vault::read_header(&v3.join(&name).join("vault")).ok();
            Some((header.map_or(0, |h| h.created().millis()), Slot::Later(id)))
        })
        .collect();
    found.sort_by_key(|(at, _slot)| core::cmp::Reverse(*at));
    found.into_iter().map(|(_at, slot)| slot).collect()
}
