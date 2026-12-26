//! Re-key: a new vault key and id, every object copied under it into a format 3 folder,
//! whose `vault.json` is written last
//! ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! The old vault is never changed. Objects are copied payload for payload, so records of
//! newer versions pass through unread. A damaged one is left out and named, never dropped in
//! silence; a disk error stops the re-key.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::{Id, VaultId};

use super::{Vault, recover};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::format::Format;
use crate::header::Header;
use crate::header::v3::{self, Moved, PreviousKey};
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::recovery::RecoveryPhrase;

/// Re-keys `old` into the empty folder `root` under `passphrase`: the new format 3 vault.
///
/// Answers it with its new recovery phrase. `vault.json` is written last, so a folder
/// without it holds an unfinished re-key, never a vault. It does not tell what was damaged and
/// left out: a caller that must know uses [`rekey_report`].
///
/// # Errors
/// [`VaultError::Retired`] for an older generation, [`VaultError::RekeyPlace`] for `old`'s
/// own folder, [`VaultError::AlreadyExists`] if `root` holds a vault or objects,
/// [`VaultError::Damaged`] for an object that did not copy exactly;
/// [`VaultError::KdfSettings`] as for [`Vault::create`]; I/O errors.
pub fn rekey(
    old: &Vault,
    root: &Path,
    passphrase: &SecretString,
    kdf: KdfParams,
) -> Result<(Vault, RecoveryPhrase), VaultError> {
    let done = rekey_report(old, root, passphrase, kdf)?;
    Ok((done.vault, done.phrase))
}

/// An object a re-key left out: its kind and raw id.
pub type Skipped = (ObjectKind, [u8; 16]);

/// What a re-key made: the new vault, its recovery phrase, and the objects it left behind.
#[derive(Debug)]
pub struct Rekeyed {
    /// The new vault.
    pub vault: Vault,
    /// Its recovery phrase, to show once.
    pub phrase: RecoveryPhrase,
    /// The kinds and raw ids, sorted, of the objects that were damaged or missing in the old
    /// folder and so were not copied. An image may be named twice, once per file.
    pub skipped: Vec<Skipped>,
}

/// [`rekey`], also telling which objects it could not copy.
///
/// # Errors
/// As [`rekey`].
pub fn rekey_report(
    old: &Vault,
    root: &Path,
    passphrase: &SecretString,
    kdf: KdfParams,
) -> Result<Rekeyed, VaultError> {
    if old.retired {
        return Err(VaultError::Retired);
    }
    if root == old.dir {
        return Err(VaultError::RekeyPlace);
    }
    if Vault::exists(root) || crate::layout::has_objects(root)? {
        return Err(VaultError::AlreadyExists);
    }
    let master = MasterKey::random()?;
    let vault_id = VaultId::random().map_err(|_err| VaultError::Random)?;
    let header = Header::fresh_in(Format::V3, vault_id, old.profile(), &master)?
        .with_passphrase(&master, passphrase, kdf)?;
    let previous = previous_keys(old, &master, &header)?;
    let new = Vault::assemble(root, v3::succeeding(header, &old.header, previous), master)?;
    let skipped = copy_all(old, &new)?;
    recover::save_new(&new.dir, &new.header)?;
    let phrase = RecoveryPhrase::from_key(&new.master);
    Ok(Rekeyed {
        vault: new,
        phrase,
        skipped,
    })
}

/// The vault key of `vault`, for the header bindings it checks.
pub(crate) const fn master_of(vault: &Vault) -> &MasterKey {
    &vault.master
}

/// The 24 words of `vault`'s key: after a re-key, the new ones to show.
pub fn recovery_phrase(vault: &Vault) -> RecoveryPhrase {
    RecoveryPhrase::from_key(&vault.master)
}

/// Opens, read-only, the older generation `vault_id` of `current` in `dir`, with the key
/// `current` keeps for it: to read what a stale device wrote there.
///
/// # Errors
/// [`VaultError::BadSecret`] if `current` keeps no key for it, [`VaultError::BadHeader`]
/// if that key does not match.
pub fn open_previous(current: &Vault, dir: &Path, vault_id: VaultId) -> Result<Vault, VaultError> {
    let key = v3::previous_keys(&current.header)
        .iter()
        .find(|key| key.vault_id() == vault_id)
        .ok_or(VaultError::BadSecret)?;
    let (master, header) = key.unwrap(&current.master, &current.header)?;
    let mut vault = Vault::assemble(dir, header, master)?;
    vault.retired = true;
    Ok(vault)
}

/// The `vault.json` stub that replaces `old`'s header once it moved.
///
/// # Errors
/// [`VaultError::BadHeader`] if it cannot be serialized.
pub fn moved_stub(old: &Vault) -> Result<Vec<u8>, VaultError> {
    moved_stub_of(&old.header)
}

/// [`moved_stub`] of the vault `header` describes, without its key.
///
/// # Errors
/// [`VaultError::BadHeader`] if it cannot be serialized.
pub fn moved_stub_of(header: &Header) -> Result<Vec<u8>, VaultError> {
    Moved::of(header).to_json()
}

/// The stub that replaces the header of `old`, a format 3 generation, once re-keyed into
/// `next`: it names `v3/<next>/vault.json`.
///
/// # Errors
/// [`VaultError::BadHeader`] if `old` is not format 3 or cannot be serialized.
pub fn moved_stub_onward(old: &Header, next: VaultId) -> Result<Vec<u8>, VaultError> {
    if old.format() != Format::V3 {
        return Err(VaultError::BadHeader);
    }
    Moved::onward(old, next).to_json()
}

fn previous_keys(
    old: &Vault,
    master: &MasterKey,
    header: &Header,
) -> Result<Vec<PreviousKey>, VaultError> {
    let mut keys = vec![PreviousKey::wrap(master, header, &old.header, &old.master)?];
    for older in v3::previous_keys(&old.header) {
        let (key, before) = older.unwrap(&old.master, &old.header)?;
        keys.push(PreviousKey::wrap(master, header, &before, &key)?);
    }
    Ok(keys)
}

/// Copies every synced object into `new`, re-encrypted and compared. One that is damaged or
/// missing in the old folder is left out and named; any other failure stops the copy.
fn copy_all(old: &Vault, new: &Vault) -> Result<Vec<Skipped>, VaultError> {
    let mut skipped = Vec::new();
    for kind in ObjectKind::SYNCED {
        for raw in old.list(kind)? {
            let id = Id::<()>::from_bytes(raw);
            let data = match old.read(kind, &id) {
                Ok(Some(found)) => found,
                Ok(None) | Err(VaultError::Damaged) => {
                    skipped.push((kind, raw));
                    continue;
                },
                Err(err) => return Err(err),
            };
            put_copy(new, kind, &id, &data)?;
            if new.read(kind, &id)?.as_deref() != Some(&*data) {
                return Err(VaultError::Damaged);
            }
        }
    }
    skipped.sort_unstable();
    Ok(skipped)
}

/// Writes one copied object; a blob is written once, so an existing one is kept.
fn put_copy(new: &Vault, kind: ObjectKind, id: &Id<()>, data: &[u8]) -> Result<(), VaultError> {
    if kind != ObjectKind::Blob {
        return new.write(kind, id, data);
    }
    match super::blob::write_new_object(new, kind, id, data) {
        Ok(()) | Err(VaultError::AlreadyExists) => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod picture_copy;
#[cfg(test)]
mod skipped;
#[cfg(test)]
mod tests;
