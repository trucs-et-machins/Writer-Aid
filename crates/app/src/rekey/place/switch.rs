//! The last step of a re-key's send: the new generation's header, then the switch of the place
//! to it (ADR 0026). Helpers come from the parent `place` module.

use std::path::Path;

use wa_sync::{Expect, FORMAT3_DIR, Remote, SyncError};
use wa_vault::{Format, HEADER_FILE, Header, VaultError};

use super::{LOST, header_path, names_stage, put_once, switch_onward};
use crate::error::AppError;
use crate::rekey::journal::Journal;
use crate::session::SessionManager;

/// Writes the header of the new generation, then switches the place to it.
pub(super) fn switch_place(
    manager: &SessionManager,
    remote: &mut dyn Remote,
    journal: &mut Journal,
    (place, stage, old): (&str, &Path, &Header),
) -> Result<(), AppError> {
    let header = std::fs::read(stage.join(HEADER_FILE))?;
    let new = Header::parse_in(&header, Format::V3)?;
    let nested = old.format() == Format::V3;
    if nested {
        let path = format!("{place}/{HEADER_FILE}");
        if !put_once(remote, &path, &header)? && !names_stage(&remote.get(&path)?.0, &header) {
            return Err(VaultError::Damaged.into());
        }
    }
    if !journal.switching {
        journal.switching = true;
        crate::rekey::journal::save(&manager.paths, journal)?;
    }
    if nested {
        let path = header_path(&manager.paths.slot(), old);
        return switch_onward(remote, (&path, old), &new);
    }
    let path = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    match remote.put(&path, &header, &Expect::Absent) {
        Ok(_rev) => Ok(()),
        Err(SyncError::Conflict(_)) if names_stage(&remote.get(&path)?.0, &header) => Ok(()),
        Err(SyncError::Conflict(_)) => Err(AppError::invalid(LOST)),
        Err(err) => Err(err.into()),
    }
}
