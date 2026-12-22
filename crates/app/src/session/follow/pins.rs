//! Pins follow a re-key the way pictures do (ADR 0029, ADR 0027): every pin file of an older
//! generation that the new one does not hold is sealed again into the new vault folder, from
//! where sync uploads it. The plaintext is copied as it is, so a live pin, a marker and a
//! record this build cannot read all keep their lineage. A pin the new folder already holds,
//! whatever its content, is never overwritten. Counting and retry are those of
//! [`images::carry`]. Pins set aside in an older `kept/` are carried the same way.

use std::fs;
use std::path::{Path, PathBuf};

use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, VaultError, read_kept, read_stored, write_new_object};

use super::images::{self, Carried};
use crate::paths::Paths;

/// Carries the pins of `old` and of its set-aside `old_kept` that `new` does not hold.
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

pub(crate) fn carry(old: &Vault, new: &Vault, old_kept: &Path, new_kept: &Path) -> Carried {
    let mut carried = images::carry(old, new, (old_kept, new_kept), &[ObjectKind::Pin]);
    for (id, file) in kept_pins(old_kept) {
        carry_kept(old, new, &id, &file, &mut carried);
    }
    carried
}

/// Carries one pin set aside in `kept`, unless the new folder holds that pin already.
fn carry_kept(old: &Vault, new: &Vault, id: &[u8; 16], file: &Path, carried: &mut Carried) {
    let object = Id::<()>::from_bytes(*id);
    match read_stored(new, ObjectKind::Pin, &object) {
        Ok(Some(_)) => return bump(&mut carried.present),
        Ok(None) => {},
        Err(_) => return bump(&mut carried.failed),
    }
    let plain = match read_kept(old, ObjectKind::Pin, &object, file) {
        Ok(Some(plain)) => plain,
        Ok(None) => return,
        Err(VaultError::Damaged) => return bump(&mut carried.unreadable),
        Err(_) => return bump(&mut carried.failed),
    };
    match write_new_object(new, ObjectKind::Pin, &object, &plain) {
        Ok(()) => bump(&mut carried.written),
        Err(VaultError::AlreadyExists) => bump(&mut carried.present),
        Err(_) => bump(&mut carried.failed),
    }
}

/// The pin files set aside in `kept`: their raw id and path.
pub(crate) fn kept_pins(kept: &Path) -> Vec<([u8; 16], PathBuf)> {
    let Ok(entries) = fs::read_dir(kept) else {
        return Vec::new();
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
