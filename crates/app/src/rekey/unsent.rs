//! The gate before a re-key sends its stage: unsent writes stop it, except image blobs the
//! place refuses (ADR 0027).

use std::sync::MutexGuard;

use wa_api::RemoteKind;

use crate::error::AppError;
use crate::session::SessionManager;
use crate::sync;

/// Sends every write that waits, so the stage holds them all.
pub(super) fn send_first(
    manager: &SessionManager,
    rounds: &MutexGuard<'_, ()>,
) -> Result<(), AppError> {
    if manager.lock().remote.kind == RemoteKind::None {
        return Ok(());
    }
    let status = sync::round(manager, rounds);
    if status.phase != wa_api::SyncPhase::Idle || blocks_rekey(&status) {
        return Err(AppError::invalid(
            "your last changes could not be sent yet. Connect, let sync finish, then start again",
        ));
    }
    Ok(())
}

/// Whether unsent writes stop a re-key: an image blob the place refuses does not, since the
/// new folder gets it and a later sync sends it (remove-old waits for the place to take it).
fn blocks_rekey(status: &wa_api::SyncStatus) -> bool {
    if status.pending == 0 {
        return false;
    }
    status.failed_files.is_empty()
        || status
            .failed_files
            .iter()
            .any(|path| !path.starts_with("blobs/"))
}
