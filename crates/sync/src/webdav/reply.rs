//! What a status means for the engine.

use crate::error::SyncError;
use crate::http::HttpResponse;

/// Passes a 2xx reply about `path` on. The errors never hold anything the server wrote.
///
/// # Errors
/// `NotFound`, `Conflict`, `Auth`, `Offline`, or about this file alone `Unreadable` or `Full`;
/// anything else, a redirect or a page to sign in included, is `Protocol`.
pub(super) fn check(reply: HttpResponse, path: &str) -> Result<HttpResponse, SyncError> {
    Err(match reply.status {
        200..=299 => return Ok(reply),
        401 => SyncError::Auth,
        403 => SyncError::unreadable(path, "refused by the server"),
        404 | 410 => SyncError::not_found(path),
        409 | 412 | 423 => SyncError::conflict(path),
        413 => SyncError::unreadable(path, "too large for the server"),
        507 => SyncError::Full(path.to_owned()),
        300..=399 => SyncError::Protocol("the address leads somewhere else".to_owned()),
        429 | 500 | 502..=506 | 508..=599 => {
            SyncError::Offline(format!("the server answered {}", reply.status))
        },
        other => SyncError::Protocol(format!("the server answered {other}")),
    })
}
