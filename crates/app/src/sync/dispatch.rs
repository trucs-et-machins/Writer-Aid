//! Answers the `sync.` calls.

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, ConnectFolder, ConnectWebDav, DisconnectRemote, DropboxBegin,
    DropboxFinish, DropboxPending, NextcloudBegin, NextcloudCancel, NextcloudFinish,
    NextcloudPending, PrepareMove, Request, SyncNow, UnreadableVersions,
};

use super::{calls, dropbox, nextcloud, round, webdav};
use crate::session::{SessionManager, reply, secret};

/// Every call answered here starts like this; the shell answers `sync.dropbox_console`.
pub(crate) const PREFIX: &str = "sync.";

/// Answers one `sync.` call; one that carries a password is wiped.
pub(crate) fn handle(manager: &SessionManager, request: Request) -> Result<Value, ApiError> {
    if request.name == ConnectWebDav::NAME {
        return secret(request, |call| webdav::connect(manager, call));
    }
    let request = &request;
    match request.name.as_str() {
        SyncNow::NAME => reply(request, |SyncNow| Ok(round::sync_now(manager))),
        ConnectFolder::NAME => reply(request, |call: ConnectFolder| {
            calls::connect_folder(manager, &call.path)
        }),
        DropboxBegin::NAME => reply(request, |call: DropboxBegin| {
            dropbox::dropbox_begin(manager, call.app_key)
        }),
        DropboxFinish::NAME => reply(request, |call: DropboxFinish| {
            dropbox::dropbox_finish(manager, &call.code)
        }),
        DropboxPending::NAME => reply(request, |DropboxPending| {
            Ok(dropbox::dropbox_pending(manager))
        }),
        NextcloudBegin::NAME => reply(request, |call: NextcloudBegin| {
            nextcloud::begin(manager, &call.address)
        }),
        NextcloudFinish::NAME => reply(request, |NextcloudFinish| nextcloud::finish(manager)),
        NextcloudPending::NAME => {
            reply(request, |NextcloudPending| Ok(nextcloud::pending(manager)))
        },
        NextcloudCancel::NAME => reply(request, |NextcloudCancel| {
            nextcloud::cancel(manager);
            Ok(())
        }),
        PrepareMove::NAME => reply(request, |PrepareMove| Ok(calls::prepare_move(manager))),
        UnreadableVersions::NAME => reply(request, |UnreadableVersions| {
            calls::unreadable_versions(manager)
        }),
        DisconnectRemote::NAME => reply(request, |DisconnectRemote| calls::disconnect(manager)),
        _ => Err(ApiError::Unsupported("unknown sync call".to_owned())),
    }
}
