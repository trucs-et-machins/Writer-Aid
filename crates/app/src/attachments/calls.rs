//! The picture calls the session answers: `image.import` and `image.get`. The picked picture
//! is cleaned with no session lock held; the write happens only if the same vault is still open.

use wa_api::{ApiError, GetImage, ImportImage, ImportedImage};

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
    let (mark, mut raw) = picked::take(manager, &call.token)?;
    let prepared = import::prepare(std::mem::take(&mut *raw))?;
    store_at(manager, mark, &prepared)
}

/// Writes `prepared` into the vault open at `mark`, and counts it as one write to sync.
pub(crate) fn store_at(
    manager: &SessionManager,
    mark: u64,
    prepared: &import::Prepared,
) -> Result<ImportedImage, AppError> {
    let created = manager.clock.now();
    let mut inner = manager.lock();
    let open = picked::open_at(&mut inner, mark)?;
    let vault = open.workspace.store().shared();
    let id = import::store(&vault, &mut open.images, prepared, created)?;
    open.workspace.store_mut().count_write();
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
