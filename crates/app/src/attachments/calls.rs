//! The picture calls the session answers: `image.import` and `image.get`. The picked picture
//! is cleaned with no session lock held; the write happens only if the same vault is still open.

use wa_api::{ApiError, GetImage, ImportImage, ImportedImage};
use wa_domain::{Id, Timestamp};
use wa_vault::Zeroizing;

use super::{base64, import, read};
use crate::error::AppError;
use crate::session::{Session, SessionManager, picked};

/// `image.import`: takes the picked picture, cleans it, then writes it into the open vault.
///
/// The token is used up by this call, whatever it answers. A lock during the cleaning drops
/// the cleaned bytes and writes nothing.
///
/// # Errors
/// [`ApiError::TokenGone`] for an unknown token, the picture refusals, [`ApiError::Locked`]
/// when the vault was locked or replaced meanwhile, [`ApiError::Storage`] for a failed write.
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
    let (mark, raw) = picked::take(manager, &call.token)?;
    let prepared = clean(raw)?;
    let id = Id::<()>::random()
        .map_err(|_err| AppError::Api(ApiError::Storage("no randomness available".to_owned())))?;
    store_at(manager, mark, &prepared, (id, manager.clock.now()))
}

/// Writes `prepared` as file `id` into the vault open at `mark`. Every file written is counted
/// as one pending write, also when a later file fails.
pub(crate) fn store_at(
    manager: &SessionManager,
    mark: u64,
    prepared: &import::Prepared,
    (id, created): (Id<()>, Timestamp),
) -> Result<ImportedImage, AppError> {
    let mut inner = manager.lock();
    let open = picked::open_at(&mut inner, mark)?;
    let vault = open.workspace.store().shared();
    let mut written = 0;
    let stored = import::store(
        &vault,
        &mut open.images,
        prepared,
        (id, created),
        &mut written,
    );
    open.workspace.store_mut().count_writes(written);
    open.publish_pictures();
    stored?;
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
    let inner = manager.lock();
    let Session::Unlocked(open) = &inner.session else {
        return Err(ApiError::Locked.into());
    };
    let plain = read::bytes_of(open.vault(), &open.images, *call.id.as_bytes())?;
    Ok(base64::encode(&plain))
}
