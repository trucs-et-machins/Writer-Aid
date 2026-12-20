//! A re-keyed vault (ADR 0020): which part of the place this device syncs, the header here
//! checked against the format of its folder, and noticing that the vault moved.

use core::cmp::Ordering;

use wa_domain::{Id, VaultId};
use wa_sync::{FORMAT3_DIR, Remote, Scope, SyncError};
use wa_vault::{
    Format, HEADER_FILE, Header, Moved, Vault, VaultError, fsx, has_foreign_objects, has_objects,
};

use crate::error::AppError;
use crate::fence::Fence;
use crate::paths::{Paths, Slot};

/// The part of the place the slot in use syncs.
pub(crate) fn scope(paths: &Paths) -> Scope {
    scope_of(&paths.at(paths.slot()))
}

/// The part of the place the vault in `paths`' slot syncs: a later slot's generation keeps
/// its header in its own folder of the place, `v3/<id>/vault.json`.
pub(crate) fn scope_of(paths: &Paths) -> Scope {
    let id = Vault::read_header(&paths.vault()).map(|header| generation(header.vault_id()));
    match paths.slot() {
        Slot::V2 => Scope::V2,
        Slot::V3 => Scope::V3(id.unwrap_or_default()),
        Slot::Later(slot) => Scope::Later(id.unwrap_or_else(|_err| generation(slot))),
    }
}

/// The folder name of the key generation `id` in `v3/` of a place.
pub(crate) fn generation(id: VaultId) -> String {
    Id::<()>::from_bytes(*id.as_bytes()).to_string()
}

/// The header here, refused unless it is of the format in use.
///
/// # Errors
/// [`VaultError::OldFormat`] or [`VaultError::NewerFormat`] for a header of another format,
/// and the errors of [`Vault::read_header`].
pub(crate) fn local_header(paths: &Paths) -> Result<Header, VaultError> {
    let header = Vault::read_header(&paths.vault())?;
    match header.format().cmp(&paths.active()) {
        Ordering::Less => Err(VaultError::OldFormat),
        Ordering::Greater => Err(VaultError::NewerFormat),
        Ordering::Equal => Ok(header),
    }
}

/// The re-key this device noticed and has not followed yet, and the slot staging it:
/// `v3/vault/` for the first format 3 generation, `v3/<id>/vault/` for a later one.
pub(crate) fn staged(paths: &Paths) -> Option<(Paths, Header)> {
    let first = paths.of(Format::V3);
    if let Some(later) = paths.next() {
        return Some(later);
    }
    let header = Vault::read_header(&first.vault()).ok()?;
    (paths.active() == Format::V2 && header.format() == Format::V3).then_some((first, header))
}

/// The slot the re-key `theirs`, found in its own folder of the place if `nested`, is
/// staged in; `None` if it cannot follow the slot in use.
fn staging(paths: &Paths, theirs: &Header, nested: bool) -> Option<Paths> {
    match (paths.active(), nested) {
        (_, true) => Some(paths.at(Slot::Later(theirs.vault_id()))),
        (Format::V2, false) => Some(paths.of(Format::V3)),
        (Format::V3, false) => None,
    }
}

/// After a round met the stub of a moved vault: fetches the place's current header and
/// stages it if it follows the vault here, so the next unlock can follow; one staged
/// before for an older re-key is dropped. True if staged. Nothing of the vault here changes.
///
/// # Errors
/// The remote's or the disk's.
pub(crate) fn notice(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
) -> Result<bool, AppError> {
    if !Vault::exists(&paths.vault()) {
        return adopt(paths, remote, fence);
    }
    let ours = local_header(paths)?;
    let Some((bytes, theirs, nested)) = current(remote)? else {
        return Ok(false);
    };
    let follows = theirs.follows(ours.vault_id(), ours.key_check());
    let slot = staging(paths, &theirs, nested);
    let Some(slot) = slot.filter(|_slot| follows && theirs.profile() == ours.profile()) else {
        return Ok(false);
    };
    for _older in 0..HOPS {
        match staged(paths) {
            Some((there, header)) if header.vault_id() != theirs.vault_id() => {
                if !unstage(paths, &there, &header)? {
                    break;
                }
            },
            Some(_) | None => break,
        }
    }
    let staged = slot.vault().join(HEADER_FILE);
    let ours_moving = crate::rekey::pending(paths) == Some(theirs.vault_id());
    if !ours_moving && fsx::read_optional(&staged)?.as_deref() != Some(bytes.as_slice()) {
        fsx::write_atomic(&staged, &bytes)?;
        log::info!("the vault was re-keyed on another device: staged to follow it");
    }
    Ok(true)
}

/// Whether a round must not run: the place holds a re-key that follows the vault here,
/// with or without the stub. Checked when one is staged, or on format 2 when the place
/// shows other formats (`others`); a staged one no longer there is dropped.
///
/// The claim is only the plain header's: the new passphrase proves it at unlock. A forged
/// one stops sync, which anyone who can write to the place can do anyway, and never the
/// unlock of the copy here.
///
/// # Errors
/// The remote's or the disk's.
pub(crate) fn blocked(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
    others: bool,
) -> Result<bool, AppError> {
    if !Vault::exists(&paths.vault()) {
        return Ok(false);
    }
    let was = staged(paths);
    if was.is_none() && !(others && paths.active() == Format::V2) {
        return Ok(false);
    }
    if notice(paths, remote, fence)? {
        return Ok(true);
    }
    if let Some((gone, header)) = was
        && unstage(paths, &gone, &header)?
    {
        log::info!("the re-key staged here is no longer on the place: dropped");
    }
    Ok(false)
}

/// Drops the header staged in `slot`; true if it did. Never the header of the vault a
/// re-key from here is moving in: after a crash its slot holds the whole new copy.
fn unstage(paths: &Paths, slot: &Paths, header: &Header) -> Result<bool, AppError> {
    if crate::rekey::pending(paths) == Some(header.vault_id()) {
        return Ok(false);
    }
    fsx::remove_optional(&slot.vault().join(HEADER_FILE))?;
    Ok(true)
}

/// On a device holding no vault, nothing of its own: takes the re-keyed vault of a place
/// as the one to join, and moves the device into `v3/`. True if it did.
///
/// # Errors
/// The remote's or the disk's, and the fence's.
pub(crate) fn adopt(
    paths: &Paths,
    remote: &mut dyn Remote,
    fence: Fence,
) -> Result<bool, AppError> {
    let old = paths.vault();
    let empty = !has_objects(&old)? || paths.join_marker().is_file();
    if paths.active() != Format::V2 || Vault::exists(&old) || !empty {
        return Ok(false);
    }
    let Some((bytes, theirs, nested)) = current(remote)? else {
        return Ok(false);
    };
    fence.check(theirs.profile())?;
    let Some(slot) = staging(paths, &theirs, nested) else {
        return Ok(false);
    };
    let new = slot.vault();
    if has_foreign_objects(&new, theirs.vault_id())? {
        return Ok(false);
    }
    fsx::write_atomic(&new.join(HEADER_FILE), &bytes)?;
    paths.activate(&slot.slot())?;
    log::info!("joining a re-keyed vault: this device uses format 3");
    Ok(true)
}

/// The bytes of the current header in `v3/` of a place, what they say, and whether it is
/// in its generation's own folder.
pub(crate) type Fetched = (Vec<u8>, Header, bool);

/// How many stubs a place may chain before its current header: generations, bounded.
const HOPS: usize = 64;

/// The current header in `v3/` of a place, if there is a readable one: `v3/vault.json`,
/// or the later generation its stubs lead to, `v3/<id>/vault.json`.
pub(crate) fn current(remote: &mut dyn Remote) -> Result<Option<Fetched>, AppError> {
    let mut at: Option<VaultId> = None;
    for _hop in 0..HOPS {
        let path = at.map_or_else(
            || format!("{FORMAT3_DIR}/{HEADER_FILE}"),
            |id| format!("{FORMAT3_DIR}/{}/{HEADER_FILE}", generation(id)),
        );
        let bytes = match remote.get(&path) {
            Ok((bytes, _rev)) => bytes,
            Err(SyncError::NotFound(_)) => return Ok(None),
            Err(err) => return Err(err.into()),
        };
        if let Some(stub) = Moved::parse(&bytes) {
            at = stub.onward_id();
            if at.is_none() {
                return Ok(None);
            }
            continue;
        }
        let Ok(header) = Header::parse_in(&bytes, Format::V3) else {
            return Ok(None);
        };
        let placed = at.is_none_or(|id| header.vault_id() == id);
        return Ok(placed.then_some((bytes, header, at.is_some())));
    }
    Ok(None)
}
