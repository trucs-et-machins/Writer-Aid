//! The calls that can end a picture's use, and the purges they make possible (ADR 0027,
//! ADR 0029): a purged map, a replaced, removed or discarded picture. The call runs first; a
//! failed purge never undoes it. With sync configured, a picture is purged only after a sync
//! round that began later brought everything: another device's map may still name it.

use std::collections::BTreeSet;

use serde_json::Value;
use wa_api::{
    ApiError, Call, DiscardImage, MapRemoveImage, MapSetImage, PurgePage, RemoteKind, Request,
    decode_args,
};
use wa_domain::{Id, ImageId, Timestamp};

use super::follow::{PAGES_DONE, STALE};
use super::unlocked::{Unlocked, on_vault};
use super::{Inner, SessionManager};
use crate::attachments;
use crate::paths::Paths;

/// Answers a call that can end a picture's use, then purges or queues the pictures it released:
/// also when a page purge failed part-way, for the pages it did take.
///
/// # Errors
/// [`ApiError::Locked`] with no open vault, or the call's own refusals; a purge never fails
/// the call.
pub(crate) fn answer(manager: &SessionManager, request: &Request) -> Result<Value, ApiError> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    let at_once = inner.remote.kind == RemoteKind::None && !pages_owed(&manager.paths);
    let ready = at_once.then(|| pictures_owed(&manager.paths));
    on_vault(&mut inner, now, |open| {
        let offered = offered(open, request)?;
        let taken = taken(request)?;
        let reply = if request.name == DiscardImage::NAME {
            Value::Null
        } else {
            let answered = open.workspace.handle(request, now);
            if answered.is_err() && request.name == PurgePage::NAME {
                release(open, now, &offered, ready);
            }
            answered?
        };
        if let Some(image) = taken {
            open.purges.taken(*image.as_bytes());
        }
        release(open, now, &offered, ready);
        Ok(reply)
    })
}

/// Purges everything queued: what an unlock does when no sync is configured.
pub(crate) fn retry(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    if pages_owed(paths) {
        return;
    }
    let owed = pictures_owed(paths);
    // With no open vault there is nothing to purge: the queue waits in its file.
    let _closed = on_vault(inner, now, |open| {
        let waiting = open.purges.waiting();
        purge_ready(open, now, &waiting, owed);
        Ok(())
    });
}

/// Purges what waited when the sync round that just succeeded began.
pub(crate) fn after_round(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    if pages_owed(paths) {
        return;
    }
    let owed = pictures_owed(paths);
    // With no open vault there is nothing to purge: the queue waits in its file.
    let _closed = on_vault(inner, now, |open| {
        let ready = open.purges.take_armed();
        purge_ready(open, now, &ready, owed);
        Ok(())
    });
}

/// Whether pages of an older key generation are still to come over: one may name a picture.
fn pages_owed(paths: &Paths) -> bool {
    let local = paths.local();
    local.join(STALE).is_file() && !local.join(PAGES_DONE).is_file()
}

/// Whether pictures of an older key generation may still come over.
fn pictures_owed(paths: &Paths) -> bool {
    paths.local().join(STALE).is_file()
}

/// The pictures a call may release: those of the purged pages, the picture a call replaces or
/// removes (its `base`), or the discarded one.
fn offered(open: &Unlocked, request: &Request) -> Result<Vec<ImageId>, ApiError> {
    match request.name.as_str() {
        PurgePage::NAME => {
            let call: PurgePage = decode_args(request)?;
            Ok(open.workspace.pictures_purged_with(call.id))
        },
        MapSetImage::NAME => {
            let call: MapSetImage = decode_args(request)?;
            Ok(call.base.into_iter().collect())
        },
        MapRemoveImage::NAME => {
            let call: MapRemoveImage = decode_args(request)?;
            Ok(call.base.into_iter().collect())
        },
        DiscardImage::NAME => {
            let call: DiscardImage = decode_args(request)?;
            Ok(vec![call.id])
        },
        _ => Ok(Vec::new()),
    }
}

/// The picture a map takes with this call, once it succeeds.
fn taken(request: &Request) -> Result<Option<ImageId>, ApiError> {
    if request.name != MapSetImage::NAME {
        return Ok(None);
    }
    let call: MapSetImage = decode_args(request)?;
    Ok(Some(call.image))
}

/// Queues the offered pictures no page names. When nothing has to be waited for, `ready` says
/// whether pictures are still owed, and everything queued is purged at once.
fn release(open: &mut Unlocked, now: Timestamp, offered: &[ImageId], ready: Option<bool>) {
    let unused = offered
        .iter()
        .filter(|image| open.workspace.picture_uses(**image) == 0)
        .map(|image| *image.as_bytes())
        .collect::<Vec<_>>();
    open.purges.add(unused);
    if let Some(owed) = ready {
        let waiting = open.purges.waiting();
        purge_ready(open, now, &waiting, owed);
    }
}

/// Purges each of `ready` that no page of the vault names, and takes it from the queue.
/// Nothing is purged while a file of the vault cannot be read: that file may be a page that
/// names the picture. A purge that fails stays queued, and so does a picture with no record
/// here while pictures of an older key generation are `owed`: it may still come over.
fn purge_ready(open: &mut Unlocked, now: Timestamp, ready: &BTreeSet<[u8; 16]>, owed: bool) {
    if ready.is_empty() {
        return;
    }
    if open.unreadable_files() > 0 {
        log::warn!("vault files could not be read: pictures are kept for now");
        return;
    }
    let mut done = Vec::new();
    for &id in ready {
        if open.workspace.picture_uses(Id::from_bytes(id)) > 0 {
            done.push(id);
            continue;
        }
        if owed && open.images.get(&id).is_none() {
            continue;
        }
        let mut written = 0;
        let vault = open.workspace.store().vault();
        match attachments::purge::purge(vault, &mut open.images, id, now, &mut written) {
            Ok(()) => done.push(id),
            Err(err) => log::warn!("a picture could not be purged yet, and is retried: {err}"),
        }
        open.workspace.store_mut().count_writes(written);
        open.publish_picture(id);
    }
    open.purges.remove(&done);
}
