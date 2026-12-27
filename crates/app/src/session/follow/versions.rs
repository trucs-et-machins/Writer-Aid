//! Pages and other versions of an older key generation, sealed again under the new key into
//! `local/conflicts/`, from where the import brings them back.

use std::path::Path;

use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, fsx, open_object, read_stored};

use super::images;
use crate::error::AppError;
use crate::files::{DeviceInfo, read_json};
use crate::load::Object;
use crate::paths::Paths;

/// Carries the pages and other versions of every copy; the count of versions set aside.
pub(super) fn carry_pages(
    vault: &Vault,
    paths: &Paths,
    copies: &[(Vault, Paths)],
) -> Result<usize, AppError> {
    let mut count = 0_usize;
    for (old, old_paths) in copies {
        count += carry_copy(old, vault, paths, old_paths)?;
    }
    Ok(count)
}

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
        object.filter(|object| object.kind != ObjectKind::Pin && !others_state(*object, paths))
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
    if matches!(read_stored(new, object.kind, &id), Ok(Some(held)) if held == plain) {
        return Ok(false);
    }
    let resealed = wa_vault::seal_object(new, object.kind, &id, &plain)?;
    let (folder, _name) = object.parts();
    let target = paths.kept().join(format!("{folder}-{id}-{tag}.wa"));
    fsx::write_atomic(&target, &resealed)?;
    Ok(true)
}

/// Whether `object` is the state of another device, which brings its own when it follows.
fn others_state(object: Object, paths: &Paths) -> bool {
    let me = read_json::<DeviceInfo>(&paths.device()).ok().flatten();
    object.kind == ObjectKind::Device && me.is_none_or(|me| *me.id.as_bytes() != object.id)
}

/// The files of `folder`, none without it.
pub(crate) fn listed(folder: &Path) -> Result<Vec<std::path::PathBuf>, AppError> {
    match std::fs::read_dir(folder) {
        Ok(entries) => Ok(entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .collect()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err.into()),
    }
}

/// The object a version set aside is of: `<folder>-<id>-<anything>.wa`.
pub(crate) fn kept_object(file: &Path) -> Option<Object> {
    let mut parts = file.file_stem()?.to_str()?.splitn(3, '-');
    let (folder, id) = (parts.next()?, parts.next()?);
    Object::parse(&format!("{folder}/{id}.wa"))
}
