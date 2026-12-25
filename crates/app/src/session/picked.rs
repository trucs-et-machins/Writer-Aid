//! The picture picked last, held in memory under a random token while the vault is open
//! (ADR 0028). Locking drops the open vault and with it the picture; a new pick replaces it.

use wa_api::ApiError;
use wa_domain::Id;
use wa_vault::Zeroizing;

use super::{Inner, Session, SessionManager, Unlocked};

/// Tag of the random ids that name picked pictures.
pub(crate) struct PictureToken;

/// One picked picture: its token and its bytes.
pub(crate) struct Picked {
    /// Random text naming the picture; holds no path and no file name.
    pub(crate) token: String,
    /// The file's bytes, wiped when dropped.
    pub(crate) bytes: Zeroizing<Vec<u8>>,
}

/// The lock count a pick starts from; `Locked` when no vault is open.
pub(crate) fn open_mark(manager: &SessionManager) -> Result<u64, ApiError> {
    let inner = manager.lock();
    match inner.session {
        Session::Unlocked(_) => Ok(inner.locks),
        Session::Locked | Session::NoVault => Err(ApiError::Locked),
    }
}

/// Drops the picked picture, if the vault open at `mark` is still open.
pub(crate) fn clear(manager: &SessionManager, mark: u64) -> Result<(), ApiError> {
    let mut inner = manager.lock();
    open_at(&mut inner, mark)?.picked = None;
    Ok(())
}

/// Holds `bytes` as the picked picture and returns its token, replacing an earlier pick.
/// `Locked` if the vault was locked or forgotten since `mark`; `bytes` is then dropped.
pub(crate) fn hold_picture(
    manager: &SessionManager,
    mark: u64,
    bytes: Zeroizing<Vec<u8>>,
) -> Result<String, ApiError> {
    let random = Id::<PictureToken>::random()
        .map_err(|_err| ApiError::Storage("no randomness available".to_owned()))?;
    let token = random.to_string();
    let mut inner = manager.lock();
    let open = open_at(&mut inner, mark)?;
    open.picked = Some(Picked {
        token: token.clone(),
        bytes,
    });
    Ok(token)
}

/// Takes the picture held under `token` out of the open vault. `TokenGone` when no picture has
/// that token; the picture held then is left as it is. The bytes leave the session with it.
pub(crate) fn take(
    manager: &SessionManager,
    token: &str,
) -> Result<(u64, Zeroizing<Vec<u8>>), ApiError> {
    let mut inner = manager.lock();
    let mark = inner.locks;
    let open = open_at(&mut inner, mark)?;
    match open.picked.take() {
        Some(picked) if picked.token == token => Ok((mark, picked.bytes)),
        other => {
            open.picked = other;
            Err(ApiError::TokenGone)
        },
    }
}

/// Drops the picked picture of the open vault, if one is open; nothing to drop otherwise.
pub(crate) fn drop_any(manager: &SessionManager) {
    if let Session::Unlocked(open) = &mut manager.lock().session {
        open.picked = None;
    }
}

/// The open vault, if it is still the one `mark` was taken from.
pub(crate) fn open_at(inner: &mut Inner, mark: u64) -> Result<&mut Unlocked, ApiError> {
    let locks = inner.locks;
    match &mut inner.session {
        Session::Unlocked(open) if locks == mark => Ok(open.as_mut()),
        Session::Unlocked(_) | Session::Locked | Session::NoVault => Err(ApiError::Locked),
    }
}
