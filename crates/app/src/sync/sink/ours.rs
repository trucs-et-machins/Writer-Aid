//! This device's own files, as the engine's questions need them.

use std::io::ErrorKind;

use wa_sync::SyncError;
use wa_vault::{HEADER_FILE, fsx, widened};

use crate::load::Object;
use crate::paths::Paths;
use crate::session::{Unlocked, rescue};

/// Whether `version` is our own file of `object`, damaged, and now saved again from memory.
pub(super) fn saved_again(open: &mut Unlocked, object: Object, version: &[u8]) -> bool {
    let (folder, name) = object.parts();
    let file = open.vault().dir().join(folder).join(name);
    let is_ours = std::fs::read(file).is_ok_and(|bytes| bytes == version);
    is_ours && rescue::again(open, &[object]) > 0
}

/// Whether a remote file that is no vault file at all may be handled at `path`: nothing of ours
/// is there, or ours is whole. The merge then sets the remote bytes aside and sends ours.
pub(super) fn may_replace(paths: &Paths, path: &str, whole: impl Fn(&[u8]) -> bool) -> bool {
    match std::fs::read(paths.vault().join(path)) {
        Ok(ours) => whole(&ours),
        Err(err) => err.kind() == ErrorKind::NotFound,
    }
}

/// Without a key: adds what `theirs` brings to this device's header, removing nothing, and
/// leaves the join for a round with the key.
pub(super) fn widen(paths: &Paths, ours: &[u8], theirs: &[u8]) -> SyncError {
    if let Some(wide) = widened(ours, theirs) {
        let file = paths.vault().join(HEADER_FILE);
        if let Err(err) = fsx::write_atomic(&file, &wide) {
            log::warn!("the header could not be widened: {err}");
        }
    }
    SyncError::Conflict(HEADER_FILE.to_owned())
}
