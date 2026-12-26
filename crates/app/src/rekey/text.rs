//! The pages and other records `rekey.remove_old` must not lose in silence (WB-72): everything
//! but images and pins, which [`images`](super::images) checks.
//!
//! What an older folder still opens and the vault in use does not is written into the vault in
//! use first. What opens nowhere is listed for the writer to confirm, by id: a damaged file
//! tells no title. A version set aside in an older `kept/` counts like a file of the folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use wa_api::{ApiError, LostImage, LostKind, RemoveOldRefusal};
use wa_domain::Id;
use wa_vault::{ObjectKind, Vault, VaultError, open_previous, read_kept, read_stored};

use super::images::refusal;
use crate::error::AppError;
use crate::load::Object;
use crate::paths::{Paths, free_damaged_name};
use crate::session::follow::{kept_object, listed};
use crate::session::{SessionManager, Unlocked};

/// The kinds checked here.
const KINDS: [ObjectKind; 5] = [
    ObjectKind::Page,
    ObjectKind::Snapshot,
    ObjectKind::Device,
    ObjectKind::Relation,
    ObjectKind::Mark,
];

/// Brings across what only the `older` folders open, and answers what opens nowhere.
///
/// # Errors
/// [`RemoveOldRefusal::NotCopied`] when something was brought across and the place (`synced`)
/// has yet to receive it; a file or folder the disk refuses.
pub(super) fn settle(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
    synced: bool,
) -> Result<Vec<LostImage>, AppError> {
    let now = manager.clock.now();
    let mut guard = manager.lock();
    let inner = &mut *guard;
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let mut lost: BTreeMap<[u8; 16], LostImage> = BTreeMap::new();
    let mut brought = 0_u32;
    for slot in older {
        let old = opened(open.vault(), slot)?;
        for (object, file) in files(slot)? {
            if opens(open.vault(), object)? {
                continue;
            }
            match read_old(old.as_ref(), object, &file)? {
                Some(plain) => {
                    restore(open, paths, object, &plain)?;
                    lost.remove(&object.id);
                    brought = brought.saturating_add(1);
                },
                None => {
                    lost.insert(object.id, entry(object, &file));
                },
            }
        }
    }
    if brought > 0 {
        log::warn!("{brought} records were brought over from an older folder");
        inner.sync.last_write = Some(now);
        if synced {
            return Err(refusal(RemoveOldRefusal::NotCopied { count: brought }));
        }
    }
    Ok(lost.into_values().collect())
}

/// The older generation in `slot`, or `None` when the vault in use has no key for it (one that
/// lost to a re-key elsewhere) or its header does not read.
fn opened(current: &Vault, slot: &Paths) -> Result<Option<Vault>, AppError> {
    let old = Vault::read_header(&slot.vault())
        .and_then(|header| open_previous(current, &slot.vault(), header.vault_id()));
    match old {
        Ok(old) => Ok(Some(old)),
        Err(err @ VaultError::Io(_)) => Err(err.into()),
        Err(_no_key) => Ok(None),
    }
}

/// Every file of the checked kinds in the folder and the `kept/` of `slot`.
fn files(slot: &Paths) -> Result<Vec<(Object, PathBuf)>, AppError> {
    let mut found = Vec::new();
    for folder in KINDS.into_iter().filter_map(ObjectKind::folder) {
        for file in listed(&slot.vault().join(folder))? {
            let name = file.file_name().and_then(|name| name.to_str());
            let object = name.and_then(|name| Object::parse(&format!("{folder}/{name}")));
            found.extend(object.map(|object| (object, file)));
        }
    }
    for file in listed(&slot.kept())? {
        let object = kept_object(&file).filter(|object| KINDS.contains(&object.kind));
        found.extend(object.map(|object| (object, file)));
    }
    Ok(found)
}

/// Whether `vault` opens `object` from its own folder.
fn opens(vault: &Vault, object: Object) -> Result<bool, AppError> {
    match read_stored(vault, object.kind, &Id::<()>::from_bytes(object.id)) {
        Ok(found) => Ok(found.is_some()),
        Err(VaultError::Damaged) => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// What the older vault reads in `file`; `None` when it is damaged or there is no key for it.
fn read_old(
    old: Option<&Vault>,
    object: Object,
    file: &Path,
) -> Result<Option<wa_vault::Zeroizing<Vec<u8>>>, AppError> {
    let Some(old) = old else {
        return Ok(None);
    };
    match read_kept(old, object.kind, &Id::<()>::from_bytes(object.id), file) {
        Ok(found) => Ok(found),
        Err(VaultError::Damaged) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

/// Writes `plain` as `object` into the open vault and shows it. A damaged file there is moved
/// to `kept/` first.
fn restore(
    open: &mut Unlocked,
    paths: &Paths,
    object: Object,
    plain: &[u8],
) -> Result<(), AppError> {
    let id = Id::<()>::from_bytes(object.id);
    if open.vault().holds_file(object.kind, &id) {
        let (folder, name) = object.parts();
        let aside = free_damaged_name(&paths.kept(), object.kind, &object.id)?;
        std::fs::rename(open.vault().dir().join(folder).join(name), aside)?;
    }
    open.vault().write(object.kind, &id, plain)?;
    open.workspace.store_mut().count_writes(1);
    open.fold(object);
    Ok(())
}

/// How the refusal lists `object`, whose damaged file is `file`.
fn entry(object: Object, file: &Path) -> LostImage {
    LostImage {
        id: Id::<()>::from_bytes(object.id).to_string(),
        bytes: std::fs::metadata(file).map_or(0, |meta| meta.len()),
        name: None,
        kind: if object.kind == ObjectKind::Page {
            LostKind::Page
        } else {
            LostKind::Other
        },
    }
}
