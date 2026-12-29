//! Removing this device's own copy of an older key generation.

use std::path::Path;

use wa_vault::fsx;

use crate::attachments::queue;
use crate::cuts;
use crate::error::AppError;
use crate::paths::{Paths, Slot};
use crate::sealed::marks;
use crate::session::follow::{PAGES_DONE, STALE};
use crate::sync::webdav_file;

/// Removes this device's copy in the older slot `slot`; `v3/local/` itself stays, as it
/// holds the marker of the slot in use.
///
/// # Errors
/// The disk's.
pub(super) fn remove(slot: &Paths) -> Result<(), AppError> {
    if let Slot::Later(_) = slot.slot() {
        return gone(&slot.format());
    }
    for dir in [slot.vault(), slot.kept(), cuts::files::folder(slot)] {
        gone(&dir)?;
    }
    let files = [
        slot.sync_state(),
        wa_sync::blob_cache_path(slot.sync_state()),
        slot.dropbox_secret(),
        webdav_file(slot),
        slot.biometric(),
        slot.local().join(queue::FILE),
        slot.local().join(marks::FILE),
    ];
    for file in files
        .into_iter()
        .chain([slot.local().join(STALE), slot.local().join(PAGES_DONE)])
    {
        fsx::remove_optional(&file)?;
    }
    Ok(())
}

fn gone(dir: &Path) -> Result<(), AppError> {
    match std::fs::remove_dir_all(dir) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _done => Ok(()),
    }
}
