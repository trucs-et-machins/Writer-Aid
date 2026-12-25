//! Pins follow a re-key the way pictures do (ADR 0029, ADR 0027): every pin file of an older
//! generation that the new one does not hold is sealed again into the new vault folder, from
//! where sync uploads it. The plaintext is copied as it is, so a live pin, a marker and a
//! record this build cannot read all keep their lineage. A pin the new folder already holds,
//! whatever its content, is never overwritten. Counting and retry are those of
//! [`images::carry`]. Pins set aside in an older `kept/` are carried the same way.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::Value;
use wa_domain::{Id, Timestamp};
use wa_sync::lineage::{Lineage, Relation};
use wa_vault::{
    ObjectKind, Vault, VaultError, read_kept, read_stored, seal_object, stored_ids,
    write_new_object,
};

use super::images::{self, Carried};
use crate::load::Object;
use crate::paths::{Paths, free_damaged_name};
use crate::session::Unlocked;

mod stash;

pub(crate) use stash::stash;

/// Folds every pin file of the open vault into the workspace, as a sync round does for a pin it
/// downloads, so that pins carried by a re-key show without another unlock. Then sweeps the
/// pins of purged pages, as the sync round does.
pub(crate) fn show_all(open: &mut Unlocked, now: Timestamp) {
    match stored_ids(open.vault(), ObjectKind::Pin) {
        Ok(ids) => {
            for id in ids {
                open.fold(Object {
                    kind: ObjectKind::Pin,
                    id,
                });
            }
        },
        Err(err) => log::warn!("pins carried by the re-key wait to show: {err}"),
    }
    if let Err(err) = open.workspace.pins().sweep(now) {
        log::warn!("pins of purged pages wait for the next round: {err}");
    }
}

/// Carries the pictures and pins of each older generation into `new`, the folder of `paths`.
pub(crate) fn carry_all(copies: &[(Vault, Paths)], new: &Vault, paths: &Paths) -> Carried {
    let mut carried = Carried::default();
    for (old, old_paths) in copies {
        carried.add(images::carry(
            old,
            new,
            (&old_paths.kept(), &paths.kept()),
            &images::IMAGE_KINDS,
        ));
        carried.add(carry(old, new, &old_paths.kept(), &paths.kept()));
    }
    carried
}

/// Carries the pins of `old` and of its set-aside `old_kept` into `new`. Each one is placed by
/// [`place`]: a pin the new folder does not hold is written as it is.
pub(crate) fn carry(old: &Vault, new: &Vault, old_kept: &Path, new_kept: &Path) -> Carried {
    let mut carried = Carried::default();
    match stored_ids(old, ObjectKind::Pin) {
        Ok(ids) => {
            for id in ids {
                carry_stored(old, new, &id, new_kept, &mut carried);
            }
        },
        Err(err) => {
            log::warn!("pins of the old key wait for a later start: {err}");
            bump(&mut carried.failed);
        },
    }
    for (id, file) in kept_pins(old_kept) {
        carry_kept((old, new, new_kept), &id, &file, &mut carried);
    }
    carried
}

/// Places one pin of an older folder.
fn carry_stored(old: &Vault, new: &Vault, id: &[u8; 16], new_kept: &Path, carried: &mut Carried) {
    match read_stored(old, ObjectKind::Pin, &Id::<()>::from_bytes(*id)) {
        Ok(Some(plain)) => place(new, new_kept, id, &plain, carried),
        Ok(None) => {},
        Err(VaultError::Damaged) => bump(&mut carried.unreadable),
        Err(_) => bump(&mut carried.failed),
    }
}

/// Places one pin set aside in an older `kept/`.
fn carry_kept(
    (old, new, new_kept): (&Vault, &Vault, &Path),
    id: &[u8; 16],
    file: &Path,
    carried: &mut Carried,
) {
    match read_kept(old, ObjectKind::Pin, &Id::<()>::from_bytes(*id), file) {
        Ok(Some(plain)) => place(new, new_kept, id, &plain, carried),
        Ok(None) => {},
        Err(VaultError::Damaged) => bump(&mut carried.unreadable),
        Err(_) => bump(&mut carried.failed),
    }
}

/// Writes a pin into `new` when it holds none; otherwise decides by lineage (see [`decide`]).
/// A damaged copy in `new` is set aside, then replaced.
fn place(new: &Vault, new_kept: &Path, id: &[u8; 16], plain: &[u8], carried: &mut Carried) {
    let object = Id::<()>::from_bytes(*id);
    match read_stored(new, ObjectKind::Pin, &object) {
        Ok(None) => match write_new_object(new, ObjectKind::Pin, &object, plain) {
            Ok(()) => bump(&mut carried.written),
            Err(VaultError::AlreadyExists) => bump(&mut carried.present),
            Err(_) => bump(&mut carried.failed),
        },
        Ok(Some(held)) => decide((new, new_kept), id, &held, plain, carried),
        Err(VaultError::Damaged) => {
            let moved = set_aside_damaged(new, new_kept, id).is_ok();
            match write_new_object(new, ObjectKind::Pin, &object, plain) {
                Ok(()) if moved => bump(&mut carried.repaired),
                _ => bump(&mut carried.failed),
            }
        },
        Err(_) => bump(&mut carried.failed),
    }
}

/// Decides between the pin `held` in `new` and `theirs` from an older folder, by the
/// lineage stamp (the same comparison sync makes). A version built on the held one replaces
/// it; a held version built on theirs, or the same content, stays. Versions neither proves
/// built on the other are both kept: the older one is set aside, and nothing is overwritten.
fn decide(
    (new, new_kept): (&Vault, &Path),
    id: &[u8; 16],
    held: &[u8],
    theirs: &[u8],
    carried: &mut Carried,
) {
    if held == theirs {
        return bump(&mut carried.present);
    }
    let relation = match (lineage_of(held), lineage_of(theirs)) {
        (Some(ours), Some(theirs_lineage)) => Lineage::compare(&ours, &theirs_lineage),
        _ => Relation::Unproven,
    };
    match relation {
        Relation::TheirsBuildsOnOurs => {
            let object = Id::<()>::from_bytes(*id);
            match new.write(ObjectKind::Pin, &object, theirs) {
                Ok(()) => bump(&mut carried.written),
                Err(_) => bump(&mut carried.failed),
            }
        },
        Relation::OursBuildsOnTheirs | Relation::SameContent => bump(&mut carried.present),
        Relation::Unproven => match set_aside_version(new, new_kept, id, theirs) {
            Ok(true) => bump(&mut carried.repaired),
            Ok(false) => bump(&mut carried.present),
            Err(_) => bump(&mut carried.failed),
        },
    }
}

/// The lineage of a pin's plaintext, or `None` when it is not JSON.
fn lineage_of(plain: &[u8]) -> Option<Lineage> {
    serde_json::from_slice::<Value>(plain)
        .ok()
        .map(|value| Lineage::of(&value))
}

/// Moves the damaged file of pin `id` out of `new` into its `kept/`.
fn set_aside_damaged(new: &Vault, new_kept: &Path, id: &[u8; 16]) -> std::io::Result<()> {
    let object = Id::<()>::from_bytes(*id);
    let from = new.dir().join("pins").join(format!("{object}.wa"));
    let to = free_damaged_name(new_kept, ObjectKind::Pin, id)?;
    fs::rename(from, to)
}

/// Keeps a losing version of pin `id` in `new_kept`, sealed under the new key, unless one
/// with the same bytes is there already. Answers whether it wrote one.
fn set_aside_version(
    new: &Vault,
    new_kept: &Path,
    id: &[u8; 16],
    plain: &[u8],
) -> Result<bool, VaultError> {
    if holds_version(new, new_kept, id, plain) {
        return Ok(false);
    }
    let object = Id::<()>::from_bytes(*id);
    let sealed = seal_object(new, ObjectKind::Pin, &object, plain)?;
    let to = free_damaged_name(new_kept, ObjectKind::Pin, id).map_err(VaultError::from)?;
    wa_vault::fsx::write_atomic(&to, &sealed)?;
    Ok(true)
}

/// Whether `kept` holds a version of pin `id` with these bytes that opens with `vault`.
fn holds_version(vault: &Vault, kept: &Path, id: &[u8; 16], plain: &[u8]) -> bool {
    let object = Id::<()>::from_bytes(*id);
    kept_pins(kept).into_iter().any(|(kept_id, file)| {
        kept_id == *id
            && matches!(
                read_kept(vault, ObjectKind::Pin, &object, &file),
                Ok(Some(held)) if held.as_slice() == plain
            )
    })
}

/// The pin files set aside in `kept`: their raw id and path.
pub(crate) fn kept_pins(kept: &Path) -> Vec<([u8; 16], PathBuf)> {
    let entries = match fs::read_dir(kept) {
        Ok(entries) => entries,
        Err(err) => {
            if err.kind() != ErrorKind::NotFound {
                log::warn!("set-aside pins wait for a later start: {err}");
            }
            return Vec::new();
        },
    };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let id = pin_of_name(path.file_name()?.to_str()?)?;
            Some((id, path))
        })
        .collect()
}

/// The raw id of a set-aside pin file, `pins-<id>-<tag>.wa`.
pub(crate) fn pin_of_name(name: &str) -> Option<[u8; 16]> {
    let mut parts = name.strip_suffix(".wa")?.splitn(3, '-');
    if parts.next()? != "pins" {
        return None;
    }
    let id = Id::<()>::parse(parts.next()?).ok()?;
    Some(*id.as_bytes())
}

const fn bump(counter: &mut u32) {
    *counter = counter.saturating_add(1);
}

#[cfg(test)]
#[path = "pins/tests.rs"]
mod tests;
