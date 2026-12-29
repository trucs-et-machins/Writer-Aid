//! What the sync status says at startup, before the first round.

use wa_api::{RemoteKind, SyncPhase, SyncProblem};
use wa_sync::SyncState;

use super::{RemoteConfig, SyncInfo, reconnect};
use crate::paths::Paths;
use crate::session::Session;

/// The bookkeeping at startup. Without a vault no sealed token can ever be opened, so a
/// join cut short says at once that the place must be connected again. Images never uploaded
/// count as waiting before the first round.
pub(crate) fn starting_info(session: &Session, remote: &RemoteConfig, paths: &Paths) -> SyncInfo {
    let mut info = SyncInfo::default();
    if matches!(session, Session::Locked) && remote.kind != RemoteKind::None {
        info.images_waiting = SyncState::load(paths.sync_state()).map_or(0, |state| {
            u32::try_from(state.unsent_blobs(&paths.vault())).unwrap_or(u32::MAX)
        });
    }
    let signs_in = remote.kind == RemoteKind::Dropbox || remote.kind.is_webdav();
    if matches!(session, Session::NoVault) && signs_in {
        info.phase = SyncPhase::Error(reconnect(remote.kind).to_owned());
        info.problem = remote.kind.is_webdav().then_some(SyncProblem::SignIn);
    }
    info
}
