//! Writing again, from the open workspace, what a damaged or missing file no longer holds
//! (ADR 0031): when a sync round meets it ([`Sink`](crate::sync)), before a re-key, and before
//! the removal of an old folder. It is the same version with the same lineage, so a newer one
//! of another device still wins.

use wa_domain::Id;
use wa_vault::{ObjectKind, VaultError, read_stored, stored_ids};

use super::Unlocked;
use super::follow::images::IMAGE_KINDS;
use crate::error::AppError;
use crate::load::Object;

/// Saves again the objects the workspace holds whose file is gone, before a sync round would take
/// an older version of them for a new file.
pub(crate) fn vanished(open: &mut Unlocked) {
    let gone = open.workspace.store().vanished();
    again(open, &gone);
}

/// Saves again every object whose file no longer opens and that the workspace still holds.
///
/// # Errors
/// A folder that cannot be listed.
pub(crate) fn all(open: &mut Unlocked) -> Result<(), AppError> {
    for kind in ObjectKind::SYNCED {
        if IMAGE_KINDS.contains(&kind) {
            continue;
        }
        let ids = stored_ids(open.vault(), kind)?;
        let objects: Vec<Object> = ids.into_iter().map(|id| Object { kind, id }).collect();
        again(open, &objects);
    }
    Ok(())
}

/// Saves each of `objects` again unless its file opens; how many it saved.
pub(crate) fn again(open: &mut Unlocked, objects: &[Object]) -> usize {
    let mut saved = 0;
    for object in objects {
        let read = read_stored(open.vault(), object.kind, &Id::<()>::from_bytes(object.id));
        if !matches!(read, Ok(None) | Err(VaultError::Damaged)) {
            continue;
        }
        let (folder, _name) = object.parts();
        open.workspace.store_mut().write_again(true);
        let written = open.workspace.write_again(folder, object.id);
        open.workspace.store_mut().write_again(false);
        match written {
            Ok(done) => saved += usize::from(done),
            Err(err) => log::warn!("a damaged file could not be written again: {err}"),
        }
    }
    if saved > 0 {
        log::info!("{saved} damaged files were written again from the open vault");
    }
    saved
}
