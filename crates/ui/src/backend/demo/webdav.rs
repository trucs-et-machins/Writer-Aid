//! Demo answers for the WebDAV places, all synthetic, and the states `?place=` shows.
//!
//! Not syncing: `list`, `nextcloud`, `waiting`, `password`, `koofr`, `dropbox`, `folder`,
//! `refused` (a service that fails the test). Connected: `connected`, `signin`,
//! `signin-nextcloud`, `signin-webdav`, `full`, `paused`, `move`, `moveleft`, `moveaway`.
//! With `?join=form` the first ones show while joining, with `?join=cut` the sign-in ones.
//! The `phone…` states are in [`super::phone_folder`].

use serde_json::Value;
use wa_api::{
    ApiError, Call, ConnectWebDav, MoveCheck, NextcloudBegin, NextcloudCancel, NextcloudFinish,
    NextcloudPending, NextcloudStart, PrepareMove, RemoteKind, Request, SessionState, SyncPhase,
    SyncProblem, SyncStatus, decode_args, encode_reply,
};
use wa_domain::Timestamp;

use super::device::{connect, idle};
use super::{Demo, preview_place};

/// What the app says about a service that fails the test.
const UNSAFE: &str = "This service can overwrite a newer version without telling. Writer Aid does not use it, to keep your text safe. Nothing was sent there but a small test file";
/// How many times the fake Nextcloud answers "not yet".
const NOT_YET: u32 = 3;
/// How long ago the faked last sync finished.
const SYNCED_AGO_MS: i64 = 2 * 60 * 1000;

/// The sync status `place` starts with; `None` if it says nothing about it. An unfinished
/// join (`?join=cut`) never synced.
pub fn starting(place: Option<&str>, join: Option<&str>, now: Timestamp) -> Option<SyncStatus> {
    let failed = |remote, problem| SyncStatus {
        phase: SyncPhase::Error("the demo's place has a problem".to_owned()),
        problem: Some(problem),
        ..idle(remote, None)
    };
    let mut status = match place? {
        "list" | "nextcloud" | "waiting" | "password" | "koofr" | "dropbox" | "folder"
        | "refused" | "phone" | "phone-ask" | "phone-still-off" | "phone-old" | "phone-browse"
        | "phone-folder" | "phone-new" => return Some(idle(RemoteKind::None, None)),
        "connected" | "move" | "moveleft" | "moveaway" => idle(RemoteKind::Koofr, None),
        "signin" => failed(RemoteKind::Koofr, SyncProblem::SignIn),
        "signin-nextcloud" => failed(RemoteKind::Nextcloud, SyncProblem::SignIn),
        "signin-webdav" => failed(RemoteKind::WebDav, SyncProblem::SignIn),
        "full" => SyncStatus {
            pending: 2,
            ..failed(RemoteKind::Koofr, SyncProblem::Full)
        },
        "paused" => failed(RemoteKind::Nextcloud, SyncProblem::LocationMissing),
        "phone-synced" => idle(RemoteKind::Folder, None),
        "phone-revoked" => SyncStatus {
            pending: 2,
            ..failed(RemoteKind::Folder, SyncProblem::NoAccess)
        },
        _ => return None,
    };
    if join.is_none() {
        let then = now.millis().saturating_sub(SYNCED_AGO_MS);
        status.last_success = Some(Timestamp::from_millis(then));
    }
    Some(status)
}

/// The Nextcloud sign-in `?place=waiting` starts with; it waits for ever.
pub fn waiting(place: Option<&str>) -> Option<(NextcloudStart, u32)> {
    (place == Some("waiting")).then(|| (sign_in("cloud.example.org"), u32::MAX))
}

/// A fake sign-in page on `server`.
fn sign_in(server: &str) -> NextcloudStart {
    NextcloudStart {
        login_url: format!("https://{server}/login/v2/flow/synthetic-demo-token"),
    }
}

/// Answers `request` if it is about a WebDAV place or a move; `None` otherwise.
pub fn answer(
    demo: &mut Demo,
    request: &Request,
    now: Timestamp,
) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        ConnectWebDav::NAME => connect_webdav(demo, request, now),
        PrepareMove::NAME => encode_reply::<PrepareMove>(&check(preview_place().as_deref())),
        NextcloudBegin::NAME => begin(demo, request),
        NextcloudPending::NAME => encode_reply::<NextcloudPending>(
            &demo.nextcloud.as_ref().map(|(start, _)| start.clone()),
        ),
        NextcloudFinish::NAME => finish(demo, now),
        NextcloudCancel::NAME => {
            demo.nextcloud = None;
            encode_reply::<NextcloudCancel>(&())
        },
        _ => return None,
    };
    Some(reply)
}

/// What the faked last round before a move left behind.
fn check(place: Option<&str>) -> MoveCheck {
    match place {
        Some("moveleft") => MoveCheck {
            reached: true,
            left: 3,
        },
        Some("moveaway") => MoveCheck {
            reached: false,
            left: 0,
        },
        Some(_) | None => MoveCheck {
            reached: true,
            left: 0,
        },
    }
}

fn connect_webdav(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<ConnectWebDav>(request)?;
    if !call.service.is_webdav() {
        return Err(ApiError::Invalid("this is not a WebDAV place".to_owned()));
    }
    if call.user.is_empty() || call.password.is_empty() {
        return Err(ApiError::Invalid(
            "the user name or the app password is empty".to_owned(),
        ));
    }
    if call.service != RemoteKind::Koofr {
        server(&call.address)?;
    }
    if preview_place().as_deref() == Some("refused") {
        return Err(ApiError::Sync(UNSAFE.to_owned()));
    }
    connect(demo, call.service, now)?;
    encode_reply::<ConnectWebDav>(&demo.sync)
}

/// The typed address without `https://`.
fn server(address: &str) -> Result<&str, ApiError> {
    let address = address.trim().trim_end_matches('/');
    if address.starts_with("http://") {
        return Err(ApiError::Invalid(
            "this address is not encrypted. Use one that starts with https://".to_owned(),
        ));
    }
    let server = address.strip_prefix("https://").unwrap_or(address);
    if server.contains('.') {
        Ok(server)
    } else {
        Err(ApiError::Invalid("the address looks wrong".to_owned()))
    }
}

fn begin(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<NextcloudBegin>(request)?;
    let start = sign_in(server(&call.address)?);
    demo.nextcloud = Some((start.clone(), NOT_YET));
    encode_reply::<NextcloudBegin>(&start)
}

/// "Not yet" a few times, then connected.
fn finish(demo: &mut Demo, now: Timestamp) -> Result<Value, ApiError> {
    if demo.session == SessionState::Locked {
        return Err(ApiError::Locked);
    }
    let Some((_, left)) = demo.nextcloud.as_mut() else {
        return Err(ApiError::Invalid("no sign-in is waiting".to_owned()));
    };
    if *left > 0 {
        *left = left.saturating_sub(1);
        return encode_reply::<NextcloudFinish>(&None);
    }
    connect(demo, RemoteKind::Nextcloud, now)?;
    encode_reply::<NextcloudFinish>(&Some(demo.sync.clone()))
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SyncProblem};
    use wa_domain::Timestamp;

    use super::{server, starting};

    #[test]
    fn each_state_starts_with_its_status() {
        let now = Timestamp::from_millis(1_800_000_000_000);
        let start = |place| starting(Some(place), None, now).unwrap();
        assert_eq!(start("list").remote, RemoteKind::None);
        assert_eq!(start("signin").problem, Some(SyncProblem::SignIn));
        assert!(start("connected").last_success.is_some(), "synced");
        assert!(starting(Some("other"), None, now).is_none(), "unknown");
        let cut = starting(Some("signin"), Some("cut"), now).unwrap();
        assert_eq!(cut.last_success, None, "never synced");
    }

    #[test]
    fn addresses_need_https_and_a_server() {
        assert_eq!(
            server("https://cloud.example.org/").unwrap(),
            "cloud.example.org"
        );
        assert_eq!(server("cloud.example.org").unwrap(), "cloud.example.org");
        assert!(server("http://cloud.example.org").is_err(), "not encrypted");
        assert!(server("cloud").is_err(), "no server");
    }
}
