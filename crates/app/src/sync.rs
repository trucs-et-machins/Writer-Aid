//! Sync: the remote configuration, its status, and rounds mirroring the vault folder.

mod calls;
mod dispatch;
mod dropbox;
pub(crate) mod guard;
mod import;
mod join;
mod keep;
mod keep_mark;
mod nextcloud;
mod open;
mod outcome;
mod peek;
pub(crate) mod rekeyed;
mod round;
mod sink;
mod starting;
mod token;
mod webdav;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wa_api::{GetPage, PageView, RemoteKind, Request, SyncPhase, SyncProblem, SyncStatus};
use wa_domain::Timestamp;

#[cfg(test)]
pub(crate) use self::calls::adopt;
#[cfg(test)]
pub(crate) use self::calls::{disconnect, disconnect_with};
pub(crate) use self::dispatch::{PREFIX, handle};
pub(crate) use self::dropbox::expire_logins;
#[cfg(test)]
pub(crate) use self::dropbox::finish_with;
pub(crate) use self::nextcloud::NextcloudLogin;
#[cfg(test)]
pub(crate) use self::nextcloud::{begin_with, cancel_with, finish_with as nextcloud_finish_with};
#[cfg(test)]
pub(crate) use self::open::open_remote_with;
use self::open::reconnect;
pub(crate) use self::open::{attach_token, open_remote};
pub(crate) use self::outcome::{failed_phase, problem_of};
pub(crate) use self::round::{round, sync_now, tick_sync, writes_waiting};
pub(crate) use self::starting::starting_info;
#[cfg(test)]
pub(crate) use self::token::open as open_sign_in;
pub(crate) use self::token::{SignIn, carry as carry_sign_in, webdav_file};
#[cfg(test)]
pub(crate) use self::webdav::connect_with;
pub(crate) use self::{import::import_kept, join::forget_join, join::refuse_create};
use crate::session::{Event, Inner, SessionManager, Unlocked, is_open_conflict};

/// The remote this device syncs with, saved in `local/remote.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RemoteConfig {
    /// Which kind of remote.
    pub(crate) kind: RemoteKind,
    /// The folder, for [`RemoteKind::Folder`].
    #[serde(default)]
    pub(crate) folder: Option<PathBuf>,
    /// The writer's Dropbox app key, for [`RemoteKind::Dropbox`].
    #[serde(default)]
    pub(crate) app_key: Option<String>,
    /// A fingerprint proving which location this is, if the remote has a stable identity:
    /// the Dropbox app key and account. The sync base always belongs to it.
    #[serde(default)]
    pub(crate) location: Option<String>,
    /// Connected empty on purpose, and no round has succeeded since: only then may a round
    /// upload to a remote without `vault.json`.
    #[serde(default)]
    pub(crate) fresh: bool,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            kind: RemoteKind::None,
            folder: None,
            app_key: None,
            location: None,
            fresh: false,
        }
    }
}

/// Sync bookkeeping, in memory only.
#[derive(Debug)]
pub(crate) struct SyncInfo {
    /// What sync is doing.
    pub(crate) phase: SyncPhase,
    /// What a failed phase is about, if the UI explains it itself.
    pub(crate) problem: Option<SyncProblem>,
    /// When the last round succeeded.
    pub(crate) last_success: Option<Timestamp>,
    /// When the last round started.
    pub(crate) last_round: Option<Timestamp>,
    /// When the workspace last wrote a file.
    pub(crate) last_write: Option<Timestamp>,
    /// Unsynced writes while no store counts them (locked).
    pub(crate) pending_locked: u32,
    /// Images still to be uploaded that no counted write stands for: the place refused them,
    /// or they waited already when the app started. Kept until the next successful round.
    pub(crate) images_waiting: u32,
    /// The last round saw a vault of another format in the place.
    pub(crate) other_versions: bool,
    /// How many files the last finished round left for later or could not read.
    pub(crate) left: u32,
    /// Vault paths the last finished round could not read or write.
    pub(crate) failed_files: Vec<String>,
}

impl Default for SyncInfo {
    fn default() -> Self {
        Self {
            phase: SyncPhase::Idle,
            problem: None,
            last_success: None,
            last_round: None,
            last_write: None,
            pending_locked: 0,
            images_waiting: 0,
            other_versions: false,
            left: 0,
            failed_files: Vec::new(),
        }
    }
}

/// The sync status, or `None` without a remote.
pub(crate) fn sync_status_of(manager: &SessionManager, inner: &mut Inner) -> Option<SyncStatus> {
    if inner.remote.kind == RemoteKind::None {
        return None;
    }
    let now = manager.clock.now();
    let pending = writes_waiting(inner).saturating_add(inner.sync.images_waiting);
    let conflicts = inner
        .session
        .unlocked_mut()
        .map_or(0, |open| open_conflicts(open, now));
    Some(SyncStatus {
        remote: inner.remote.kind,
        phase: inner.sync.phase.clone(),
        pending,
        conflicts,
        last_success: inner.sync.last_success,
        problem: inner.sync.problem,
        other_versions: inner.sync.other_versions,
        failed_files: inner.sync.failed_files.clone(),
        app_key: inner.remote.app_key.clone(),
    })
}

/// The status sync calls answer; remote `none` when nothing is configured.
pub(crate) fn sync_reply(manager: &SessionManager) -> SyncStatus {
    let mut inner = manager.lock();
    sync_status_of(manager, &mut inner).unwrap_or(SyncStatus {
        remote: RemoteKind::None,
        phase: SyncPhase::Idle,
        pending: 0,
        conflicts: 0,
        last_success: None,
        problem: None,
        other_versions: false,
        failed_files: Vec::new(),
        app_key: None,
    })
}

/// Tells the UI the sync status.
pub(crate) fn emit_sync(manager: &SessionManager) {
    let status = sync_reply(manager);
    manager.emit(Event::Sync(status));
}

/// Counts open conflict copies (pages not trashed or untagged, relations, marks, shown pins).
fn open_conflicts(unlocked: &mut Unlocked, now: Timestamp) -> u32 {
    let (conflicts, workspace) = (&mut unlocked.conflicts, &mut unlocked.workspace);
    conflicts.retain(|&id| {
        Request::new(&GetPage { id })
            .and_then(|request| workspace.handle(&request, now))
            .ok()
            .and_then(|reply| serde_json::from_value::<PageView>(reply).ok())
            .is_some_and(|view| is_open_conflict(&view.page))
    });
    let copies = conflicts.len()
        + workspace.relations().flagged()
        + workspace.marks().open_conflicts()
        + workspace.pins().open_conflicts();
    u32::try_from(copies).unwrap_or(u32::MAX)
}
