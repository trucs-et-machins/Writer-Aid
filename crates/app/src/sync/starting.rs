//! What the sync status says at startup, before the first round.

use wa_api::{RemoteKind, SyncPhase};
use wa_sync::SyncState;

use super::{RECONNECT, RemoteConfig, SyncInfo};
use crate::paths::Paths;
use crate::session::Session;

/// The bookkeeping at startup. Without a vault no sealed token can ever be opened, so a
/// Dropbox join cut short says at once that it must be linked again. Images never uploaded
/// count as waiting before the first round.
pub(crate) fn starting_info(session: &Session, remote: &RemoteConfig, paths: &Paths) -> SyncInfo {
    let mut info = SyncInfo::default();
    if matches!(session, Session::Locked) && remote.kind != RemoteKind::None {
        info.images_waiting = SyncState::load(paths.sync_state()).map_or(0, |state| {
            u32::try_from(state.unsent_blobs(&paths.vault())).unwrap_or(u32::MAX)
        });
    }
    if matches!(session, Session::NoVault) && remote.kind == RemoteKind::Dropbox {
        info.phase = SyncPhase::Error(RECONNECT.to_owned());
    }
    info
}
