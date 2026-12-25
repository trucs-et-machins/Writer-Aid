//! The pins of a generation that lost a rival re-key (ADR 0026, ADR 0029): every pin file of it,
//! and every pin set aside in its `kept/`, is sealed under the older key into that key's `kept/`
//! as `pins-<id>-lost[-n].wa`, from where [`carry`](super::carry) brings it to the winner. No
//! version there is written over, and one already there with the same bytes is not repeated.

use std::path::Path;

use wa_domain::Id;
use wa_vault::{
    ObjectKind, Vault, VaultError, Zeroizing, read_kept, read_stored, seal_object, stored_ids,
};

use super::{holds_version, pin_of_name};
use crate::error::AppError;
use crate::session::follow::listed;

/// Seals the pins of `ours` and of `ours_kept` under `older`, into `kept`. A pin file that does
/// not open is logged and stays in the losing folder.
///
/// # Errors
/// Reads or writes the disk refused: the pins are not all set aside, so this must run again.
pub(crate) fn stash(
    (ours, ours_kept): (&Vault, &Path),
    (older, kept): (&Vault, &Path),
) -> Result<(), AppError> {
    for id in stored_ids(ours, ObjectKind::Pin)? {
        let found = read_stored(ours, ObjectKind::Pin, &Id::<()>::from_bytes(id));
        put(older, kept, &id, found)?;
    }
    for file in listed(ours_kept)? {
        let name = file.file_name().and_then(|name| name.to_str());
        if let Some(id) = name.and_then(pin_of_name) {
            let object = Id::<()>::from_bytes(id);
            put(
                older,
                kept,
                &id,
                read_kept(ours, ObjectKind::Pin, &object, &file),
            )?;
        }
    }
    Ok(())
}

/// Writes one version of pin `id` under the first free name.
fn put(
    older: &Vault,
    kept: &Path,
    id: &[u8; 16],
    found: Result<Option<Zeroizing<Vec<u8>>>, VaultError>,
) -> Result<(), AppError> {
    let plain = match found {
        Ok(Some(plain)) => plain,
        Ok(None) => return Ok(()),
        Err(err @ VaultError::Io(_)) => return Err(err.into()),
        Err(err) => {
            log::warn!("a pin of a re-key that lost could not be read and stays: {err}");
            return Ok(());
        },
    };
    if holds_version(older, kept, id, &plain) {
        return Ok(());
    }
    let object = Id::<()>::from_bytes(*id);
    let sealed = seal_object(older, ObjectKind::Pin, &object, &plain)?;
    std::fs::create_dir_all(kept)?;
    let mut name = kept.join(format!("pins-{object}-lost.wa"));
    let mut next = 0_u32;
    while name.try_exists()? {
        next = next.saturating_add(1);
        name = kept.join(format!("pins-{object}-lost-{next}.wa"));
    }
    wa_vault::fsx::write_atomic(&name, &sealed)?;
    Ok(())
}
