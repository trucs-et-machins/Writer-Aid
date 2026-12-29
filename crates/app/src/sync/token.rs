//! How this device signs in to its place, sealed with the vault key in `local/secrets/`:
//! `dropbox.bin` holds the refresh token, `webdav.bin` the account of a WebDAV place.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wa_api::RemoteKind;
use wa_sync::dropbox::RefreshToken;
use wa_sync::webdav::{Account, Address, Writing};
use wa_vault::{Vault, fsx};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::error::AppError;
use crate::paths::Paths;

/// The sign-in of the place in use. Wiped when dropped.
#[derive(Debug)]
pub(crate) enum SignIn {
    /// A Dropbox refresh token.
    Dropbox(RefreshToken),
    /// An account of a WebDAV service.
    WebDav(DavSignIn),
}

impl SignIn {
    /// Whether the server made it for this device alone.
    pub(crate) const fn is_ours_alone(&self) -> bool {
        matches!(self, Self::WebDav(dav) if dav.granted)
    }
}

/// The account of a WebDAV place, and what the connect test found out about it.
#[derive(Debug)]
pub(crate) struct DavSignIn {
    /// Where it is and who signs in.
    pub(crate) account: Account,
    /// How files must be written there.
    pub(crate) writing: Writing,
    /// Random: keeps the fingerprint in `remote.json` from being guessed.
    pub(crate) salt: String,
    /// This device's name for the files it uploads aside.
    pub(crate) device: String,
    /// Whether the server made the app password for this device alone, so it is withdrawn
    /// when the place is disconnected.
    pub(crate) granted: bool,
}

/// [`DavSignIn`] as it is sealed.
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
struct Stored {
    address: String,
    user: String,
    password: String,
    aside: bool,
    salt: String,
    device: String,
    granted: bool,
}

/// Seals `token` with the vault and saves it.
pub(crate) fn seal(vault: &Vault, paths: &Paths, token: &SignIn) -> Result<(), AppError> {
    match token {
        SignIn::Dropbox(token) => {
            let sealed = vault.seal(token.secret().as_bytes())?;
            fsx::write_atomic(&paths.dropbox_secret(), &sealed)?;
        },
        SignIn::WebDav(dav) => {
            let stored = Stored {
                address: dav.account.address().as_text(),
                user: dav.account.user().to_owned(),
                password: dav.account.password().to_owned(),
                aside: dav.writing == Writing::Aside,
                salt: dav.salt.clone(),
                device: dav.device.clone(),
                granted: dav.granted,
            };
            let plain = serde_json::to_vec(&stored).map_err(|_err| AppError::Malformed)?;
            let sealed = vault.seal(&Zeroizing::new(plain))?;
            fsx::write_atomic(&webdav_file(paths), &sealed)?;
        },
    }
    Ok(())
}

/// The sealed account of a WebDAV place, beside the Dropbox token.
pub(crate) fn webdav_file(paths: &Paths) -> PathBuf {
    paths.dropbox_secret().with_file_name("webdav.bin")
}

/// The sealed sign-in for a place of `kind`, if this device has one.
pub(crate) fn open(
    vault: &Vault,
    paths: &Paths,
    kind: RemoteKind,
) -> Result<Option<SignIn>, AppError> {
    let file = if kind.is_webdav() {
        webdav_file(paths)
    } else {
        paths.dropbox_secret()
    };
    let Some(sealed) = fsx::read_optional(&file)? else {
        return Ok(None);
    };
    let plain = vault.open(&sealed)?;
    if kind.is_webdav() {
        let stored: Stored = serde_json::from_slice(&plain).map_err(|_err| AppError::Malformed)?;
        let address = Address::webdav(&stored.address)?;
        return Ok(Some(SignIn::WebDav(DavSignIn {
            account: Account::new(address, &stored.user, &stored.password)?,
            writing: if stored.aside {
                Writing::Aside
            } else {
                Writing::Direct
            },
            salt: stored.salt.clone(),
            device: stored.device.clone(),
            granted: stored.granted,
        })));
    }
    let text = core::str::from_utf8(&plain).map_err(|_err| AppError::Malformed)?;
    Ok(Some(SignIn::Dropbox(RefreshToken::new(text.to_owned()))))
}

/// Deletes the sealed sign-ins, also those a re-key left in older slots under the old key.
pub(crate) fn forget(paths: &Paths) -> Result<(), AppError> {
    let older = paths.older();
    for slot in older.iter().chain([paths]) {
        fsx::remove_optional(&slot.dropbox_secret())?;
        fsx::remove_optional(&webdav_file(slot))?;
    }
    Ok(())
}

/// `account` sealed in memory, for a lock.
pub(crate) fn seal_account(vault: &Vault, account: &Account) -> Result<Vec<u8>, AppError> {
    let parts = [
        account.address().as_text(),
        account.user().to_owned(),
        account.password().to_owned(),
    ]
    .map(Zeroizing::new);
    let texts = parts.each_ref().map(|part| part.as_str());
    let plain = serde_json::to_vec(&texts).map_err(|_err| AppError::Malformed)?;
    Ok(vault.seal(&Zeroizing::new(plain))?)
}

/// The account in `sealed`.
pub(crate) fn open_account(vault: &Vault, sealed: &[u8]) -> Result<Account, AppError> {
    let plain = vault.open(sealed)?;
    let parts: [Zeroizing<String>; 3] = serde_json::from_slice::<[String; 3]>(&plain)
        .map_err(|_err| AppError::Malformed)?
        .map(Zeroizing::new);
    let [address, user, password] = &parts;
    Ok(Account::new(Address::webdav(address)?, user, password)?)
}

/// The sealed sign-ins of `from`, sealed again for `to` under the key of a re-keyed vault.
pub(crate) fn carry(old: &Vault, new: &Vault, from: &Paths, to: &Paths) -> Result<(), AppError> {
    let files = [
        (from.dropbox_secret(), to.dropbox_secret()),
        (webdav_file(from), webdav_file(to)),
    ];
    for (file, target) in files {
        let Some(sealed) = fsx::read_optional(&file)? else {
            continue;
        };
        let Ok(plain) = old.open(&sealed) else {
            log::warn!("a sealed sign-in could not be carried over");
            continue;
        };
        fsx::write_atomic(&target, &new.seal(&plain)?)?;
    }
    Ok(())
}

/// A copy of `token` for one remote; both copies are wiped when dropped.
pub(crate) fn copy(token: &RefreshToken) -> RefreshToken {
    RefreshToken::new(token.secret().to_owned())
}
