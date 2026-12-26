//! Following a re-key (ADR 0020): the unlock that moves this device into `v3/`, and the
//! import of what it wrote under the old key and never sent.
//!
//! The old slot is never changed or removed: it stays the only copy of that work until
//! the copies are in the new vault. `v3/local/active` is written last, so a crash before
//! it leaves the device on the old generation, ready to follow again.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::{Id, Timestamp, VaultId};
use wa_vault::{Format, ObjectKind, Vault, fsx, open_object, open_previous};

use super::Inner;
use crate::error::AppError;
use crate::fence::Fence;
use crate::load::Object;
use crate::paths::Paths;
use crate::sync::rekeyed;

mod carried;
pub(crate) mod images;
mod lost;
pub(crate) mod pins;

pub(crate) use lost::{losing_base, stash_lost};

/// In the new slot's `local/`: the old vault whose unsent writes still have to be carried
/// over.
pub(crate) const STALE: &str = "stale.json";

/// Unlocks the re-keyed vault this device staged, and moves the device into it. `None`
/// unless `passphrase` opens the staged header and it proves to follow the vault here
/// (it holds this vault's key): then the usual unlock goes on, so the old passphrase
/// always opens the copy here.
///
/// # Errors
/// Any error reading the vaults or writing the new slot, which leaves the old one in use.
pub(crate) fn unlock(
    paths: &Paths,
    fence: Fence,
    passphrase: &SecretString,
) -> Result<Option<Vault>, AppError> {
    let Some((new_paths, staged)) = rekeyed::staged(paths) else {
        return Ok(None);
    };
    let mut old_paths = paths.at(paths.slot());
    let Ok(new) = Vault::unlock(&new_paths.vault(), passphrase) else {
        return Ok(None);
    };
    fence.check(new.profile())?;
    let mut before = Vault::read_header(&old_paths.vault())?;
    if rekeyed::rival(&before, &staged) {
        crate::sealed::drain::refuse_stranded(paths)?;
        old_paths = lost::stashed(paths, &old_paths)?;
        before = Vault::read_header(&old_paths.vault())?;
    }
    let Ok(old) = open_previous(&new, &old_paths.vault(), before.vault_id()) else {
        log::warn!("the staged re-key does not hold this vault's key: not followed");
        return Ok(None);
    };
    carry_secret(&old, &new, &old_paths, &new_paths)?;
    let stale = serde_json::to_vec(&before.vault_id()).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&new_paths.local().join(STALE), &stale)?;
    paths.activate(&new_paths.slot())?;
    crate::sealed::files::refresh_key_logged(&new_paths, &new);
    log::info!("followed a re-key: this device now uses its new key generation");
    Ok(Some(new))
}

/// The sealed Dropbox sign-in, sealed again under the new key.
pub(crate) fn carry_secret(
    old: &Vault,
    new: &Vault,
    from: &Paths,
    to: &Paths,
) -> Result<(), AppError> {
    let Some(sealed) = fsx::read_optional(&from.dropbox_secret())? else {
        return Ok(());
    };
    let Ok(plain) = old.open(&sealed) else {
        log::warn!("the sealed Dropbox sign-in could not be carried over");
        return Ok(());
    };
    fsx::write_atomic(&to.dropbox_secret(), &new.seal(&plain)?)?;
    Ok(())
}

/// In the new slot's `local/`: the pages of the stale note are carried, so only images wait.
pub(crate) const PAGES_DONE: &str = "stale-pages.done";

/// After a round that brought everything: sets aside, to import, every version the old
/// copies here hold, then carries the images they hold that this generation does not open
/// (ADR 0027). Images go one file at a time and never block the pages. The note stays while
/// an image is still to bring across, and pages are not carried again once their marker is
/// written. Pages are retried at the next round on any error; the images are tried once per
/// unlock, so a pending image waits for the next unlock once that try has run.
pub(crate) fn import_stale(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let file = paths.local().join(STALE);
    let marker = paths.local().join(PAGES_DONE);
    if paths.active() != Format::V3 || !file.is_file() {
        return;
    }
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    if marker.is_file() && open.image_passes > 0 {
        return;
    }
    let copies = match copies(open.vault(), paths, &file) {
        Ok(copies) => copies,
        Err(err) => return log::warn!("versions written under the old key wait: {err}"),
    };
    if !marker.is_file() {
        match carry_pages(open.vault(), paths, &copies) {
            Ok(count) => {
                if let Err(err) = fsx::write_atomic(&marker, b"") {
                    return log::warn!("the pages are carried but their marker waits: {err}");
                }
                log::info!("{count} versions written under the old key are set aside to import");
            },
            Err(err) => return log::warn!("versions written under the old key wait: {err}"),
        }
    }
    let carried = pins::carry_all(&copies, open.vault(), paths);
    open.pass_done(carried.written, &carried.rewritten);
    pins::show_all(open, now);
    if carried.pending() > 0 {
        return log::warn!("{} images wait for a later start", carried.pending());
    }
    for done in [&file, &marker] {
        if let Err(err) = fsx::remove_optional(done) {
            log::warn!("the stale import is done but a note stays: {err}");
        }
    }
    log::info!("images are across: {} written", carried.written);
}

/// The older copies the note chain names, newest first, each opened under its key.
fn copies(vault: &Vault, paths: &Paths, file: &Path) -> Result<Vec<(Vault, Paths)>, AppError> {
    let mut found = Vec::new();
    let mut next = Some(file.to_path_buf());
    for _generation in 0..HOPS {
        let Some(note) = next.take() else {
            break;
        };
        let bytes = fsx::read_optional(&note)?.unwrap_or_default();
        let id: VaultId = serde_json::from_slice(&bytes).map_err(|_err| AppError::Malformed)?;
        let Some(old_paths) = paths.holding(id) else {
            log::warn!("the older copy to bring over is no longer here");
            break;
        };
        let old = open_previous(vault, &old_paths.vault(), id)?;
        next = Some(old_paths.local().join(STALE)).filter(|older| older.is_file());
        found.push((old, old_paths));
    }
    Ok(found)
}

/// Carries the pages and other versions of every copy; the count of versions set aside.
fn carry_pages(vault: &Vault, paths: &Paths, copies: &[(Vault, Paths)]) -> Result<usize, AppError> {
    let mut count = 0_usize;
    for (old, old_paths) in copies {
        count += carry_copy(old, vault, paths, old_paths)?;
    }
    Ok(count)
}

/// How many older copies one import walks back through, at most.
const HOPS: usize = 64;

/// Seals again every version the older copy in `old_paths` holds, its conflicts too.
pub(super) fn carry_copy(
    old: &Vault,
    vault: &Vault,
    paths: &Paths,
    old_paths: &Paths,
) -> Result<usize, AppError> {
    let mut count = 0_usize;
    let tag = old.vault_id().to_string();
    for folder in ObjectKind::SYNCED
        .into_iter()
        .filter(|kind| !images::IMAGE_KINDS.contains(kind))
        .filter_map(ObjectKind::folder)
    {
        for entry in listed(&old_paths.vault().join(folder))? {
            let name = entry
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let object = Object::parse(&format!("{folder}/{name}"));
            let tag = format!("stale{tag}");
            count += usize::from(carry(old, vault, object, (&entry, &tag), paths)?);
        }
    }
    for (n, kept) in listed(&old_paths.kept())?.iter().enumerate() {
        let tag = format!("stale{tag}-kept{n}");
        count += usize::from(carry(old, vault, kept_object(kept), (kept, &tag), paths)?);
    }
    Ok(count)
}

/// Seals one old version again under the new key, into `local/conflicts/` as
/// `<folder>-<id>-<tag>.wa`. Carrying it again writes the same file, and importing a
/// version already held adds nothing, so a crash before `stale.json` is removed is safe.
fn carry(
    old: &Vault,
    new: &Vault,
    object: Option<Object>,
    (source, tag): (&Path, &str),
    paths: &Paths,
) -> Result<bool, AppError> {
    let Some(object) =
        object.filter(|object| !matches!(object.kind, ObjectKind::Device | ObjectKind::Pin))
    else {
        return Ok(false);
    };
    let Some(sealed) = fsx::read_optional(source)? else {
        return Ok(false);
    };
    let id = Id::<()>::from_bytes(object.id);
    let Ok(plain) = open_object(old, object.kind, &id, &sealed) else {
        log::warn!("an old version could not be read and stays in the format 2 folder");
        return Ok(false);
    };
    let resealed = wa_vault::seal_object(new, object.kind, &id, &plain)?;
    let (folder, _name) = object.parts();
    let target = paths.kept().join(format!("{folder}-{id}-{tag}.wa"));
    fsx::write_atomic(&target, &resealed)?;
    Ok(true)
}

/// The files of `folder`, none without it.
fn listed(folder: &Path) -> Result<Vec<std::path::PathBuf>, AppError> {
    match std::fs::read_dir(folder) {
        Ok(entries) => Ok(entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .collect()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err.into()),
    }
}

/// The object a version set aside is of: `<folder>-<id>-<anything>.wa`.
fn kept_object(file: &Path) -> Option<Object> {
    let mut parts = file.file_stem()?.to_str()?.splitn(3, '-');
    let (folder, id) = (parts.next()?, parts.next()?);
    Object::parse(&format!("{folder}/{id}.wa"))
}
