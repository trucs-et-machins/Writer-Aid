//! The picture picked last, held in memory under a random token while the vault is open
//! (ADR 0028). Locking drops the open vault and with it the picture; a new pick replaces it.

use wa_api::ApiError;
use wa_domain::Id;
use wa_vault::Zeroizing;

use super::{Inner, Session, SessionManager, Unlocked};

/// Tag of the random ids that name picked pictures.
pub(crate) struct PictureToken;

/// One picked picture: its token and its bytes.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the import (next PR) reads the token and takes the bytes"
    )
)]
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

/// The open vault, if it is still the one `mark` was taken from.
fn open_at(inner: &mut Inner, mark: u64) -> Result<&mut Unlocked, ApiError> {
    let locks = inner.locks;
    match &mut inner.session {
        Session::Unlocked(open) if locks == mark => Ok(open.as_mut()),
        Session::Unlocked(_) | Session::Locked | Session::NoVault => Err(ApiError::Locked),
    }
}
