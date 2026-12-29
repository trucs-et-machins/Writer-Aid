//! Connecting a WebDAV place: Nextcloud, Koofr or another service. Handled by the app shell.
//! Passwords travel only in these calls, and `Debug` never shows them.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::Call;
use crate::sync::{RemoteKind, SyncStatus};

/// Tests the service, makes it the place this device syncs with, and syncs once.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectWebDav {
    /// [`RemoteKind::Nextcloud`], [`RemoteKind::Koofr`] or [`RemoteKind::WebDav`].
    pub service: RemoteKind,
    /// The address as typed; ignored for Koofr, which has one address.
    pub address: String,
    /// The user name, or the e-mail address of the account.
    pub user: String,
    /// The app password.
    pub password: String,
}

impl fmt::Debug for ConnectWebDav {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConnectWebDav")
            .field("service", &self.service)
            .finish_non_exhaustive()
    }
}

impl Call for ConnectWebDav {
    const NAME: &'static str = "sync.connect_webdav";
    type Reply = SyncStatus;
}

/// Before moving to another place: syncs a full round with the present one and answers what
/// it left behind. Changes nothing else; [`DisconnectRemote`](crate::DisconnectRemote) comes next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrepareMove;

/// Answer to [`PrepareMove`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveCheck {
    /// Whether the round reached the present place and finished.
    pub reached: bool,
    /// Files it left for later or could not read: text may be only in the present place.
    pub left: u32,
}

impl Call for PrepareMove {
    const NAME: &'static str = "sync.prepare_move";
    type Reply = MoveCheck;
}

/// Starts signing in to Nextcloud through the browser, which the app opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextcloudBegin {
    /// The server's address as typed, with or without `https://`.
    pub address: String,
}

/// A Nextcloud sign-in under way.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextcloudStart {
    /// The page where the writer signs in and grants access.
    pub login_url: String,
}

impl fmt::Debug for NextcloudStart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NextcloudStart").finish_non_exhaustive()
    }
}

impl Call for NextcloudBegin {
    const NAME: &'static str = "sync.nextcloud_begin";
    type Reply = NextcloudStart;
}

/// The Nextcloud sign-in still waiting, if any; answered in every session state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextcloudPending;

impl Call for NextcloudPending {
    const NAME: &'static str = "sync.nextcloud_pending";
    type Reply = Option<NextcloudStart>;
}

/// Asks once whether access was granted; then connects and syncs. `None` while it waits.
/// The UI repeats it every few seconds while the sign-in shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextcloudFinish;

impl Call for NextcloudFinish {
    const NAME: &'static str = "sync.nextcloud_finish";
    type Reply = Option<SyncStatus>;
}

/// Drops the Nextcloud sign-in under way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextcloudCancel;

impl Call for NextcloudCancel {
    const NAME: &'static str = "sync.nextcloud_cancel";
    type Reply = ();
}

#[cfg(test)]
mod tests {
    use super::{ConnectWebDav, NextcloudStart};
    use crate::RemoteKind;

    #[test]
    fn debug_shows_no_address_user_or_password() {
        let call = ConnectWebDav {
            service: RemoteKind::Koofr,
            address: "https://canary.example".to_owned(),
            user: "canary-user".to_owned(),
            password: "canary-password".to_owned(),
        };
        let start = NextcloudStart {
            login_url: "https://canary.example/login/v2/flow/x".to_owned(),
        };
        let shown = format!("{call:?} {start:?}");
        assert!(shown.contains("Koofr"), "{shown}");
        assert!(!shown.contains("canary"), "{shown}");
    }

    #[test]
    fn kinds_have_stable_wire_names() {
        let names = [RemoteKind::Nextcloud, RemoteKind::Koofr, RemoteKind::WebDav]
            .map(|kind| serde_json::to_value(kind).unwrap());
        assert_eq!(names, ["nextcloud", "koofr", "web_dav"]);
    }
}
