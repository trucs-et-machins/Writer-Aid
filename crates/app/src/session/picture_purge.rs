//! The calls that can end a picture's use, and the purges they make possible (ADR 0027,
//! ADR 0029): a purged map, a replaced picture and a removed picture. The call runs first;
//! a failed purge never undoes it, and the picture waits for the next such call.

use serde_json::Value;
use wa_api::{ApiError, Call, MapRemoveImage, MapSetImage, PurgePage, Request, decode_args};
use wa_domain::{Id, ImageId, Timestamp};

use super::SessionManager;
use super::unlocked::Unlocked;
use crate::attachments;

/// Answers a call that can end a picture's use, then purges the pictures it released.
///
/// # Errors
/// [`ApiError::Locked`] with no open vault, or the call's own refusals; a purge never fails
/// the call.
pub(crate) fn answer(manager: &SessionManager, request: &Request) -> Result<Value, ApiError> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let offered = offered(open, request)?;
    let reply = open.workspace.handle(request, now)?;
    release_pictures(open, now, &offered);
    Ok(reply)
}

/// The pictures a call may release: the picture of a purged map, or the picture a call
/// replaces or removes (its `base`).
fn offered(open: &Unlocked, request: &Request) -> Result<Vec<ImageId>, ApiError> {
    match request.name.as_str() {
        PurgePage::NAME => {
            let call: PurgePage = decode_args(request)?;
            Ok(open.workspace.map_picture(call.id).into_iter().collect())
        },
        MapSetImage::NAME => {
            let call: MapSetImage = decode_args(request)?;
            Ok(call.base.into_iter().collect())
        },
        MapRemoveImage::NAME => {
            let call: MapRemoveImage = decode_args(request)?;
            Ok(call.base.into_iter().collect())
        },
        _ => Ok(Vec::new()),
    }
}

/// Purges each offered picture that no page of the vault names any longer, and retries the
/// pictures whose purge failed before. Nothing is purged while a file of the vault cannot be
/// read: that file may be a page that names the picture. A purge that fails is kept for the
/// next call of this session; it is not kept across a lock.
fn release_pictures(open: &mut Unlocked, now: Timestamp, offered: &[ImageId]) {
    open.purges
        .extend(offered.iter().map(|image| *image.as_bytes()));
    let queue = std::mem::take(&mut open.purges);
    if open.unreadable_files() > 0 {
        log::warn!("vault files could not be read: pictures are kept for now");
        open.purges = queue;
        return;
    }
    for id in queue {
        if open.workspace.picture_uses(Id::from_bytes(id)) > 0 {
            continue;
        }
        let vault = open.workspace.store().vault();
        match attachments::purge::purge(vault, &mut open.images, id, now) {
            Ok(()) => open.publish_picture(id),
            Err(err) => {
                log::warn!("a picture could not be purged yet, and is retried: {err}");
                open.purges.insert(id);
            },
        }
    }
}
