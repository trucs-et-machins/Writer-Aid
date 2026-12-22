//! The picture calls the session answers: `image.import`, `image.get` and `devices.old_builds`.
//! The picked picture is cleaned with no session lock held; the write happens only if the same
//! vault is still open.

use wa_api::{ApiError, GetImage, ImportImage, ImportedImage, OldDevice};
use wa_domain::{Id, Timestamp};
use wa_vault::Zeroizing;

use super::{base64, first, import, read};
use crate::error::AppError;
use crate::session::{Session, SessionManager, picked};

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

/// [`import()`] with the cleaning step given: the session lock is free while `clean` runs.
pub(crate) fn import_with(
    manager: &SessionManager,
    call: &ImportImage,
    clean: impl FnOnce(Zeroizing<Vec<u8>>) -> Result<import::Prepared, ApiError>,
) -> Result<ImportedImage, AppError> {
    first::admit(manager, call.anyway)?;
    let (mark, raw) = picked::take(manager, &call.token)?;
    let prepared = clean(raw)?;
    let id = Id::<()>::random()
        .map_err(|_err| AppError::Api(ApiError::Storage("no randomness available".to_owned())))?;
    store_at(manager, mark, &prepared, (id, manager.clock.now()))
}

/// Writes `prepared` as file `id` into the vault open at `mark`. Every file written is counted
/// as one pending write, also when a later file fails. The device check is not repeated here:
/// [`first::admit`] ran before the picture was taken, so a device listed during the cleaning
/// does not lose the picture (ADR 0027). The device file is written as a text save writes it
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

/// `image.get`: the stored bytes of a picture, base64 encoded.
///
/// # Errors
/// [`ApiError::Locked`] with no open vault; the picture states of [`read::bytes_of`].
pub(crate) fn get(manager: &SessionManager, call: &GetImage) -> Result<String, AppError> {
    let mut inner = manager.lock();
    let Session::Unlocked(open) = &mut inner.session else {
        return Err(ApiError::Locked.into());
    };
    let id = *call.id.as_bytes();
    let was_damaged = open.images.is_damaged(&id);
    let read = read::bytes_of(open.vault(), &open.images, id);
    match read {
        Ok(_) if was_damaged => {
            open.images.clear_damaged(id);
            open.publish_picture(id);
        },
        Err(ApiError::PictureDamaged) => {
            open.images.mark_damaged(id);
            open.publish_picture(id);
        },
        _ => {},
    }
    Ok(base64::encode(&read?))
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
