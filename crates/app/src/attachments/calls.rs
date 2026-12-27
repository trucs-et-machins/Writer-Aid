//! The picture calls the session answers: `image.import`, `image.get` and `devices.old_builds`.
//! The picked picture is cleaned with no session lock held; the write happens only if the same
//! vault is still open.

use wa_api::{
    ApiError, Call as _, GetImage, ImageData, ImportImage, ImportedImage, MapGet, OldDevice,
    Request, decode_args,
};
use wa_domain::{Id, Timestamp};
use wa_vault::{ObjectKind, Zeroizing};

use super::progress::{QUIET, Teller};
use super::{base64, first, import, read};
use crate::error::AppError;
use crate::session::{Session, SessionManager, Unlocked, picked};

/// `image.import`: takes the picked picture, cleans it, then writes it into the open vault.
///
/// The device check ([`first::admit`]) runs first: a refusal writes nothing and keeps the token.
/// The token is used up by any other answer. A lock during the cleaning drops the cleaned bytes
/// and writes nothing.
///
/// # Errors
/// [`ApiError::TokenGone`] for an unknown token, the picture refusals, `OldDevices` for the
/// first picture while an older device is listed, [`ApiError::Locked`] when the vault was
/// locked or replaced meanwhile, [`ApiError::Storage`] for a failed write.
pub(crate) fn import(
    manager: &SessionManager,
    call: &ImportImage,
) -> Result<ImportedImage, AppError> {
    import_with(manager, call, import::prepare)
}

/// [`import()`] with the cleaning step given: the session lock is free while `clean` runs, and
/// what `clean` reports goes to the UI ([`Teller`]).
pub(crate) fn import_with(
    manager: &SessionManager,
    call: &ImportImage,
    clean: impl FnOnce(Zeroizing<Vec<u8>>, &dyn Fn(u8)) -> Result<import::Prepared, ApiError>,
) -> Result<ImportedImage, AppError> {
    first::admit(manager, call.anyway)?;
    let (mark, raw) = picked::take(manager, &call.token)?;
    let teller = Teller::begin(manager, mark, &call.token, QUIET);
    let prepared = clean(raw, &|percent| teller.tell(percent))?;
    let id = Id::<()>::random()
        .map_err(|_err| AppError::Api(ApiError::Storage("no randomness available".to_owned())))?;
    store_at(manager, mark, &prepared, (id, manager.clock.now()))
}

/// Writes `prepared` as file `id` into the vault open at `mark`. Every file written is counted
/// as one pending write, also when a later file fails. The device check is not repeated here:
/// [`first::admit`] ran before the picture was taken, so a device listed during the cleaning
/// does not lose the picture (ADR 0027). The picture is held in the purge queue first: if no
/// map takes it before the vault locks, it is purged after a later unlock (WB-74). The device file is written as a text save writes it
/// (WB-59).
pub(crate) fn store_at(
    manager: &SessionManager,
    mark: u64,
    prepared: &import::Prepared,
    (id, created): (Id<()>, Timestamp),
) -> Result<ImportedImage, AppError> {
    let mut inner = manager.lock();
    let open = picked::open_at(&mut inner, mark)?;
    let shared = open.workspace.store().shared();
    open.purges.hold(*id.as_bytes());
    let mut written = 0;
    let stored = import::store(
        &shared,
        &mut open.images,
        prepared,
        (id, created),
        &mut written,
    );
    open.workspace.store_mut().count_writes(written);
    open.publish_picture(*id.as_bytes());
    stored?;
    if let Err(err) = open.workspace.devices().write_state(created) {
        log::warn!("this device's state could not be written after an import: {err}");
    }
    Ok(ImportedImage {
        id,
        width: prepared.width,
        height: prepared.height,
    })
}

/// `image.get`: the stored bytes of a picture, base64 encoded, and their type. The session
/// lock is held for reading the file only, not for hashing or encoding.
///
/// # Errors
/// [`ApiError::Locked`] with no open vault; the picture states of [`read::stored_of`], and
/// [`ApiError::PictureDamaged`] when the bytes do not match the record.
pub(crate) fn get(manager: &SessionManager, call: &GetImage) -> Result<ImageData, AppError> {
    let id = *call.id.as_bytes();
    let (mark, found) = {
        let mut inner = manager.lock();
        let mark = inner.locks;
        let Session::Unlocked(open) = &mut inner.session else {
            return Err(ApiError::Locked.into());
        };
        (mark, read::stored_of(open.vault(), &open.images, id))
    };
    let checked = found.and_then(|(plain, picture)| {
        if read::matches_record(&plain, &picture) {
            Ok((plain, picture.mime))
        } else {
            Err(ApiError::PictureDamaged)
        }
    });
    let damaged = match &checked {
        Ok(_) => Some(false),
        Err(ApiError::PictureDamaged) => Some(true),
        Err(_) => None,
    };
    note_read(manager, mark, id, damaged);
    let (plain, mime) = checked?;
    Ok(ImageData {
        mime,
        data: base64::encode(&plain),
    })
}

/// Keeps what a read found about picture `id`, if the vault open at `mark` is still open:
/// whether its bytes are damaged, or `None` when there was nothing to read. `map.get` then
/// shows the same state.
fn note_read(manager: &SessionManager, mark: u64, id: [u8; 16], damaged: Option<bool>) {
    let mut inner = manager.lock();
    if inner.locks != mark {
        return;
    }
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    match damaged {
        Some(true) => open.images.mark_damaged(id),
        Some(false) => open.images.clear_damaged(id),
        None => {},
    }
    recheck(open, id);
}

/// Hands the workspace the state of picture `id` as its files are now. A blob file that is
/// gone takes its damage mark with it, so one that comes back is judged afresh. No blob is
/// opened.
fn recheck(open: &mut Unlocked, id: [u8; 16]) {
    let blob = Id::<()>::from_bytes(id);
    if !open.vault().holds_file(ObjectKind::Blob, &blob) {
        open.images.clear_damaged(id);
    }
    open.publish_picture(id);
}

/// Before `request` is answered: rechecks the picture of the map a `map.get` asks for, so it
/// shows the state `image.get` would find.
pub(crate) fn before(open: &mut Unlocked, request: &Request) {
    if request.name != MapGet::NAME {
        return;
    }
    let map = decode_args::<MapGet>(request).ok();
    if let Some(image) = map.and_then(|call| open.workspace.map_picture(call.id)) {
        recheck(open, *image.as_bytes());
    }
}

/// `devices.old_builds`: the other devices that would refuse the first picture now. Empty
/// when nothing would be refused (see [`wa_api::OldBuilds`]).
///
/// # Errors
/// [`ApiError::Locked`] with no open vault.
pub(crate) fn old_builds(manager: &SessionManager) -> Result<Vec<OldDevice>, AppError> {
    let mut inner = manager.lock();
    let vault = first::vault_id(&mut inner)?;
    let already = first::remembered(&inner.settings, vault);
    let open = inner
        .session
        .unlocked_mut()
        .ok_or(AppError::Api(ApiError::Locked))?;
    match first::check_open(open, already) {
        Ok(_passed) => Ok(Vec::new()),
        Err(AppError::Api(ApiError::OldDevices { devices })) => Ok(devices),
        Err(err) => Err(err),
    }
}
