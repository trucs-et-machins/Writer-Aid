//! A re-key in the sync place: every object sent to `v3/<new id>/`, then the switch: from
//! format 2, `v3/vault.json` and the stub left in `v2/`; from format 3, the new header in
//! `v3/<new id>/vault.json` and the stub over the old generation's header.

use std::path::Path;

use wa_domain::VaultId;
use wa_sync::{Expect, FORMAT_DIR, FORMAT3_DIR, Remote, SyncError};
use wa_vault::{Format, HEADER_FILE, Header, Moved, VaultError, moved_stub_of, moved_stub_onward};

use super::journal::{Journal, files};
use crate::error::AppError;
use crate::paths::Slot;
use crate::session::SessionManager;
use crate::sync::rekeyed::{self, generation};

/// Why a re-key stops when another one switched first.
pub(crate) const LOST: &str = "another device re-keyed this vault first. Nothing of yours \
     was lost: lock, then unlock with the passphrase set there";

/// Sends the stage, then switches; the files a crash already sent are kept. `old` is the
/// header of the generation re-keyed. Once the place switched, a file there that differs
/// was written by a device that followed: it stays, and so do files they added.
///
/// # Errors
/// [`LOST`] when another re-key switched first, and the remote's errors, which a resume
/// takes up again.
pub(super) fn publish(
    manager: &SessionManager,
    remote: &mut dyn Remote,
    journal: &mut Journal,
    (stage, old): (&Path, &Header),
) -> Result<(), AppError> {
    let place = format!("{FORMAT3_DIR}/{}", generation(journal.vault_id));
    let files = files(stage)?;
    let mut since: Option<bool> = None;
    for (done, (path, bytes)) in files.iter().enumerate() {
        if path == HEADER_FILE {
            continue;
        }
        match put_once(remote, &format!("{place}/{path}"), bytes) {
            Ok(true) => {},
            Ok(false) => {
                let switched = match since {
                    Some(known) => known,
                    None => journal.switching && switched(remote, stage)?,
                };
                since = Some(switched);
                if !switched {
                    return Err(VaultError::Damaged.into());
                }
            },
            Err(_) if path.starts_with("blobs/") => {
                log::warn!("an image could not be sent to the place yet: a later sync sends it");
            },
            Err(err) => return Err(err),
        }
        manager.lock().rekey.done = u32::try_from(done + 1).unwrap_or(u32::MAX);
    }
    let header = std::fs::read(stage.join(HEADER_FILE))?;
    let new = Header::parse_in(&header, Format::V3)?;
    let nested = old.format() == Format::V3;
    if nested {
        let path = format!("{place}/{HEADER_FILE}");
        if !put_once(remote, &path, &header)? && !names_stage(&remote.get(&path)?.0, &header) {
            return Err(VaultError::Damaged.into());
        }
    }
    if !journal.switching {
        journal.switching = true;
        super::journal::save(&manager.paths, journal)?;
    }
    if nested {
        let path = header_path(&manager.paths.slot(), old);
        return switch_onward(remote, (&path, old), &new);
    }
    let path = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    match remote.put(&path, &header, &Expect::Absent) {
        Ok(_rev) => Ok(()),
        Err(SyncError::Conflict(_)) if names_stage(&remote.get(&path)?.0, &header) => Ok(()),
        Err(SyncError::Conflict(_)) => Err(AppError::invalid(LOST)),
        Err(err) => Err(err.into()),
    }
}

/// How often the switch tries again while the old header keeps changing (slots joined).
const TRIES: usize = 8;

/// The switch of a re-key from format 3: one write of the stub over the header of `old`,
/// expecting the revision read, so of two racing re-keys one wins.
fn switch_onward(
    remote: &mut dyn Remote,
    (path, old): (&str, &Header),
    new: &Header,
) -> Result<(), AppError> {
    let stub = moved_stub_onward(old, new.vault_id())?;
    for _try in 0..TRIES {
        let expect = match remote.get(path) {
            Err(SyncError::NotFound(_)) => Expect::Absent,
            Err(err) => return Err(err.into()),
            Ok((there, _rev)) if Moved::parse(&there).is_some() => {
                let ours = Moved::parse(&there).and_then(|moved| moved.onward_id());
                return if ours == Some(new.vault_id()) {
                    Ok(())
                } else {
                    Err(AppError::invalid(LOST))
                };
            },
            Ok((there, rev)) => match Header::parse_in(&there, Format::V3) {
                Ok(header) if header.vault_id() == old.vault_id() => Expect::Rev(rev),
                Ok(_) | Err(_) => return Err(AppError::invalid(LOST)),
            },
        };
        match remote.put(path, &stub, &expect) {
            Ok(_rev) => return Ok(()),
            Err(SyncError::Conflict(_)) => {},
            Err(err) => return Err(err.into()),
        }
    }
    Err(AppError::invalid(
        "the sync place kept changing during the switch: resume the re-key",
    ))
}

/// Where the header of the format 3 generation `header`, kept here in `slot`, lives in a
/// place: a later slot's in its own folder.
pub(crate) fn header_path(slot: &Slot, header: &Header) -> String {
    match slot {
        Slot::Later(_) => format!(
            "{FORMAT3_DIR}/{}/{HEADER_FILE}",
            generation(header.vault_id())
        ),
        Slot::V2 | Slot::V3 => format!("{FORMAT3_DIR}/{HEADER_FILE}"),
    }
}

/// Whether the header `there` names the staged vault (`staged`, its header bytes): same
/// vault id and key, whatever slots it holds since.
fn names_stage(there: &[u8], staged: &[u8]) -> bool {
    let parse = |bytes| Header::parse_in(bytes, Format::V3).ok();
    parse(there)
        .zip(parse(staged))
        .is_some_and(|(there, staged)| {
            there.vault_id() == staged.vault_id() && there.key_check() == staged.key_check()
        })
}

/// Whether the place names the staged vault, or a later re-key of it: the switch
/// happened. Any other answer there (nothing, another re-key's header) means it did not.
///
/// # Errors
/// The remote's errors: then nobody can tell, and the re-key must not be cancelled.
pub(super) fn switched(remote: &mut dyn Remote, stage: &Path) -> Result<bool, AppError> {
    let staged = Header::parse_in(&std::fs::read(stage.join(HEADER_FILE))?, Format::V3)?;
    let current = rekeyed::current(remote)?;
    Ok(current.is_some_and(|(_bytes, there, _nested)| {
        let same = there.vault_id() == staged.vault_id() && there.key_check() == staged.key_check();
        same || there.follows(staged.vault_id(), staged.key_check())
    }))
}

/// Puts `bytes` at `path` unless a file is there; true if the file there is `bytes`.
fn put_once(remote: &mut dyn Remote, path: &str, bytes: &[u8]) -> Result<bool, AppError> {
    match remote.put(path, bytes, &Expect::Absent) {
        Ok(_rev) => Ok(true),
        Err(SyncError::Conflict(_)) => Ok(remote.get(path)?.0 == bytes),
        Err(err) => Err(err.into()),
    }
}

/// Makes `v2/vault.json` the stub of `old`, the format 2 header of this vault, so v0.4.1
/// stops before writing: written when missing, or over that header. True if it wrote.
///
/// # Errors
/// [`VaultError::BadHeader`] if `old` is not format 2; the remote's errors.
pub(crate) fn keep_stub(remote: &mut dyn Remote, old: &Header) -> Result<bool, AppError> {
    if old.format() != Format::V2 {
        return Err(VaultError::BadHeader.into());
    }
    let stub = moved_stub_of(old)?;
    let path = format!("{FORMAT_DIR}/{HEADER_FILE}");
    let expect = match remote.get(&path) {
        Err(SyncError::NotFound(_)) => Expect::Absent,
        Err(err) => return Err(err.into()),
        Ok((bytes, _rev)) if Moved::parse(&bytes).is_some() => return Ok(false),
        Ok((bytes, rev)) => match Header::parse_in(&bytes, Format::V2) {
            Ok(there) if there.vault_id() == old.vault_id() => Expect::Rev(rev),
            Ok(_) | Err(_) => return Ok(false),
        },
    };
    remote.put(&path, &stub, &expect)?;
    log::info!("the old folder of the sync place points to the re-keyed vault again");
    Ok(true)
}

/// Refuses with [`LOST`] when the chain from the header place of `start` never reaches
/// `current`: another re-key won there.
fn leads(
    remote: &mut dyn Remote,
    start: Option<VaultId>,
    current: &Header,
) -> Result<(), AppError> {
    let reached = rekeyed::leads_to(remote, start, current.vault_id())?;
    if reached == Some(false) {
        return Err(AppError::invalid(LOST));
    }
    Ok(())
}

/// Makes the header place of `old` (kept here in `slot`), an older generation of
/// `current` (in the slot `now`), its stub again if the place lost it or holds `old`'s own
/// header there. True if it wrote.
///
/// # Errors
/// [`LOST`] when a stub there leads past `current`: another re-key won; the remote's errors.
pub(crate) fn keep_stub_of(
    remote: &mut dyn Remote,
    (slot, old): (&Slot, &Header),
    (now, current): (&Slot, &Header),
) -> Result<bool, AppError> {
    let start = matches!(slot, Slot::Later(_)).then(|| old.vault_id());
    if old.format() == Format::V2 {
        leads(remote, None, current)?;
        return keep_stub(remote, old);
    }
    if !matches!(now, Slot::Later(_)) {
        return Ok(false);
    }
    let path = header_path(slot, old);
    let expect = match remote.get(&path) {
        Err(SyncError::NotFound(_)) => Expect::Absent,
        Err(err) => return Err(err.into()),
        Ok((bytes, _rev)) if Moved::parse(&bytes).is_some() => {
            return leads(remote, start, current).map(|()| false);
        },
        Ok((bytes, rev)) => match Header::parse_in(&bytes, Format::V3) {
            Ok(there) if there.vault_id() == old.vault_id() => Expect::Rev(rev),
            Ok(_) | Err(_) => return Ok(false),
        },
    };
    remote.put(&path, &moved_stub_onward(old, current.vault_id())?, &expect)?;
    log::info!("an older generation's header in the sync place points onward again");
    Ok(true)
}

#[cfg(test)]
mod tests;
