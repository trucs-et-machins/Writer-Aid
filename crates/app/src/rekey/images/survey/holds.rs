//! Which older folders have anything Remove-old could lose: pictures or pins.

use std::fs;
use std::io;
use std::path::Path;

use super::kept::kept_ids;
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::pins::kept_pins;

/// Whether an older folder or its `kept/` holds a picture or a pin; older folders with neither
/// are not opened at all.
pub(super) fn holds_pictures_or_pins(slot: &Paths) -> Result<bool, AppError> {
    let vault = slot.vault();
    let folder = |name: &str| folder_present(&vault.join(name));
    Ok(folder("attachments")?
        || folder("blobs")?
        || folder("pins")?
        || !kept_ids(&slot.kept()).is_empty()
        || !kept_pins(&slot.kept()).is_empty())
}

/// Whether `path` is a folder. A missing one is `false`; anything else that is not a folder, or
/// that cannot be read, refuses, so an older folder is never skipped in silence.
pub(super) fn folder_present(path: &Path) -> Result<bool, AppError> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Err(AppError::invalid(
            "an older folder could not be read: nothing was removed",
        )),
    }
}
