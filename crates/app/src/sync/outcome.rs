//! What a finished sync round leaves behind: status, pending count, reloads, messages.

use std::sync::Arc;

use wa_api::{ApiError, RemoteKind, SyncPhase, SyncProblem};
use wa_sync::{SyncError, SyncReport};
use wa_vault::{Vault, VaultError};

use super::import_kept;
use crate::error::{AppError, sync_reason};
use crate::session::picture_purge;
use crate::session::{Inner, Session, SessionManager, import_stale, lock_inner, notice};

/// Records the outcome; true if the session changed (a vault arrived on a device that had
/// none, or `vault.json` changed under the open vault) and the UI should hear it.
pub(super) fn conclude(
    manager: &SessionManager,
    inner: &mut Inner,
    pending_at_start: u32,
    outcome: &Result<SyncReport, AppError>,
) -> bool {
    let mut changed = false;
    match outcome {
        Ok(report) => {
            inner.sync.phase = SyncPhase::Idle;
            inner.sync.problem = report.full.then_some(SyncProblem::Full);
            inner.sync.left = u32::try_from(report.skipped.len()).unwrap_or(u32::MAX);
            inner.sync.last_success = Some(manager.clock.now());
            inner.sync.failed_files.clone_from(&report.failed);
            let synced = synced_writes(report, pending_at_start);
            mark_synced(inner, synced);
            let left = pending_at_start.saturating_sub(synced);
            inner.sync.images_waiting = images_beyond(report, left);
            if report.header_changed {
                changed = refresh_header(manager, inner);
            }
            changed |= notice(inner, manager.clock.now());
            import_stale(inner, &manager.paths, manager.clock.now());
            log_report(report);
        },
        Err(err) => {
            inner.sync.phase = failed_phase(err);
            inner.sync.problem = problem_of(err, inner.remote.kind);
            log::warn!("sync failed: {err}");
            changed |= matches!(err, AppError::Vault(VaultError::Moved));
        },
    }
    import_kept(inner, &manager.paths, manager.clock.now());
    if outcome.as_ref().is_ok_and(brought_every_page) {
        picture_purge::after_round(inner, &manager.paths, manager.clock.now());
    }
    let arrived =
        matches!(inner.session, Session::NoVault) && Vault::exists(&manager.paths.vault());
    if arrived {
        inner.session = Session::Locked;
        log::info!("a vault arrived from the remote");
    }
    changed || arrived
}

/// Whether the round left nothing behind that could name a picture: only blobs may be left.
fn brought_every_page(report: &SyncReport) -> bool {
    let mut left = report.skipped.iter().chain(&report.failed);
    left.all(|path| wa_sync::is_blob(path))
}

/// How many of the writes pending at the start of the round it took care of.
///
/// All of them when nothing was left for later but images the place refused, which
/// [`images_beyond`] counts from then on; otherwise only one per file sent, since a skipped
/// file still holds a write (several writes to one file make one upload).
pub(super) fn synced_writes(report: &SyncReport, pending_at_start: u32) -> u32 {
    let refused =
        |path: &String| report.failed.contains(path) && report.unsent_blobs.contains(path);
    if report.skipped.iter().all(refused) {
        return pending_at_start;
    }
    let sent = report.uploaded.len();
    pending_at_start.min(u32::try_from(sent).unwrap_or(u32::MAX))
}

/// How many images still to be uploaded are not among the `left` writes that stay counted: an
/// image left for later may still hold its own write, and none is counted twice.
pub(super) fn images_beyond(report: &SyncReport, left: u32) -> u32 {
    u32::try_from(report.unsent_blobs.len())
        .unwrap_or(u32::MAX)
        .saturating_sub(left)
}

/// Forgets `count` uploaded writes, wherever they are counted now.
fn mark_synced(inner: &mut Inner, count: u32) {
    match inner.session.unlocked_mut() {
        Some(open) => open.workspace.store_mut().synced(count),
        None => inner.sync.pending_locked = inner.sync.pending_locked.saturating_sub(count),
    }
}

/// Sync replaced `vault.json` (a passphrase changed on another device): the open vault
/// takes the new header in, or locks when it no longer fits its key or this build. The
/// workspace stays: it knows which texts the editor may still have open.
/// True if a vault was open.
fn refresh_header(manager: &SessionManager, inner: &mut Inner) -> bool {
    let Some(open) = inner.session.unlocked_mut() else {
        return false;
    };
    let fresh = open
        .vault()
        .reread_header()
        .map_err(AppError::from)
        .and_then(|vault| {
            manager.fence.check(vault.profile())?;
            Ok(vault)
        });
    match fresh {
        Ok(vault) => {
            open.workspace.store_mut().use_vault(Arc::new(vault));
            log::info!("the vault header changed on another device and was reloaded");
        },
        Err(err) => {
            log::warn!("the synced vault header does not fit the open vault ({err}): locking");
            lock_inner(inner, &manager.paths);
        },
    }
    true
}

fn log_report(report: &SyncReport) {
    log::info!(
        "sync: {} up, {} down, {} conflicts, {} for later, {} unreadable",
        report.uploaded.len(),
        report.downloaded.len(),
        report.conflicts.len(),
        report.skipped.len(),
        report.failed.len()
    );
}

/// What a failed round is about, told by the kind of error and never by its wording.
pub(crate) const fn problem_of(err: &AppError, kind: RemoteKind) -> Option<SyncProblem> {
    match err {
        AppError::Sync(SyncError::Vanished) => Some(SyncProblem::LocationMissing),
        AppError::Sync(SyncError::Auth) if kind.is_webdav() => Some(SyncProblem::SignIn),
        AppError::Sync(SyncError::NoAccess) => Some(SyncProblem::NoAccess),
        AppError::Sync(SyncError::Full(_)) => Some(SyncProblem::Full),
        AppError::Api(_)
        | AppError::Vault(_)
        | AppError::Sync(_)
        | AppError::Io(_)
        | AppError::Malformed => None,
    }
}

/// The phase a failed round leaves behind.
pub(crate) fn failed_phase(err: &AppError) -> SyncPhase {
    match err {
        AppError::Sync(SyncError::Offline(_)) => SyncPhase::Offline,
        AppError::Sync(sync) => SyncPhase::Error(sync_reason(sync).to_owned()),
        AppError::Api(ApiError::Invalid(reason) | ApiError::Unsupported(reason)) => {
            SyncPhase::Error(reason.clone())
        },
        AppError::Api(api) => SyncPhase::Error(api.to_string()),
        AppError::Vault(_) | AppError::Io(_) | AppError::Malformed => {
            SyncPhase::Error(err.to_string())
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_sync::SyncReport;

    use super::{images_beyond, synced_writes};

    #[test]
    fn only_what_was_sent_counts_when_files_were_left_for_later() {
        let mut report = SyncReport::default();
        assert_eq!(synced_writes(&report, 7), 7, "nothing left: all done");
        report.uploaded = vec!["pages/a.wa".to_owned()];
        report.skipped = vec!["pages/b.wa".to_owned()];
        assert_eq!(synced_writes(&report, 7), 1, "one file sent, one left");
        assert_eq!(synced_writes(&report, 0), 0, "never below zero");
    }

    #[test]
    fn a_picture_import_is_two_writes_taken_off_file_by_file() {
        let blob = "blobs/a.wa".to_owned();
        let record = "attachments/a.wa".to_owned();
        let full = SyncReport {
            uploaded: vec![blob.clone(), record.clone()],
            ..SyncReport::default()
        };
        assert_eq!(synced_writes(&full, 2), 2, "a full round takes both");
        let blob_only = SyncReport {
            uploaded: vec![blob.clone()],
            skipped: vec![record.clone()],
            ..SyncReport::default()
        };
        assert_eq!(
            synced_writes(&blob_only, 2),
            1,
            "the record is still pending"
        );
        let neither = SyncReport {
            skipped: vec![blob, record],
            failed: vec!["blobs/a.wa".to_owned()],
            ..SyncReport::default()
        };
        assert_eq!(
            synced_writes(&neither, 2),
            0,
            "nothing uploaded takes nothing off"
        );
    }

    #[test]
    fn a_refused_picture_leaves_the_writes_and_counts_once_as_an_image() {
        let blob = "blobs/a.wa".to_owned();
        let page = "pages/b.wa".to_owned();
        let refused = SyncReport {
            uploaded: vec!["attachments/a.wa".to_owned()],
            skipped: vec![blob.clone()],
            failed: vec![blob.clone()],
            unsent_blobs: vec![blob.clone()],
            ..SyncReport::default()
        };
        assert_eq!(synced_writes(&refused, 5), 5, "no write waits for it");
        assert_eq!(images_beyond(&refused, 0), 1, "the image does");
        let with_page = SyncReport {
            skipped: vec![blob.clone(), page.clone()],
            failed: vec![blob.clone(), page],
            ..refused
        };
        assert_eq!(synced_writes(&with_page, 3), 1, "a page still waits");
        let delayed = SyncReport {
            skipped: vec![blob.clone()],
            unsent_blobs: vec![blob],
            ..SyncReport::default()
        };
        assert_eq!(
            synced_writes(&delayed, 1),
            0,
            "not reached: its write stays"
        );
        assert_eq!(images_beyond(&delayed, 1), 0, "and is not counted twice");
        assert_eq!(images_beyond(&delayed, 0), 1, "after a restart no write is");
    }
}
