//! The pages and other records `rekey.remove_old` must not lose in silence (WB-72): everything
//! but images and pins, which [`images`](super::images) checks.
//!
//! What the vault in use does not open is saved again from memory first, else brought over from
//! the newest older folder that opens it. That can be an older version, as the last one is
//! damaged or gone: it is listed for the writer to confirm before it comes back, as is what
//! opens nowhere, by id: a damaged file tells no title. A version set aside in an older `kept/`
//! counts like a file of the folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use wa_api::{ApiError, LostImage, LostKind, RemoveOldRefusal};
use wa_domain::Id;
use wa_sync::{RemoteEntry, SyncState};
use wa_vault::{ObjectKind, Vault, VaultError, fsx, open_previous, read_kept, read_stored};

use super::images::refusal;
use crate::error::AppError;
use crate::load::Object;
use crate::paths::{Paths, free_damaged_name};
use crate::session::follow::{kept_object, listed};
use crate::session::{SessionManager, Unlocked, rescue};

/// The kinds checked here.
const KINDS: [ObjectKind; 5] = [
    ObjectKind::Page,
    ObjectKind::Snapshot,
    ObjectKind::Device,
    ObjectKind::Relation,
    ObjectKind::Mark,
];

/// What [`settle`] found and did.
#[derive(Default)]
struct Found {
    /// What the writer confirms.
    lost: BTreeMap<[u8; 16], LostImage>,
    /// Records written into the vault in use.
    brought: u32,
}

/// Brings across what only the `older` folders open, newest first, and answers what the writer
/// has to confirm: what opens nowhere, and what only comes back in an older version, which is
/// not touched before it is in `confirmed`.
///
/// # Errors
/// [`RemoveOldRefusal::NotCopied`] when something was brought across and the place (`synced`)
/// has yet to receive it; a file or folder the disk refuses.
pub(super) fn settle(
    manager: &SessionManager,
    older: &[Paths],
    synced: bool,
    confirmed: &[String],
) -> Result<Vec<LostImage>, AppError> {
    let now = manager.clock.now();
    let mut guard = manager.lock();
    let inner = &mut *guard;
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let mut found = Found::default();
    for slot in older {
        let old = opened(open.vault(), slot)?;
        for (object, file) in files(slot)? {
            if !opens(open.vault(), object)? {
                let paths = (&manager.paths, file.as_path());
                one(open, paths, (old.as_ref(), object), confirmed, &mut found)?;
            }
        }
    }
    if found.brought > 0 {
        log::warn!("{} records were brought over", found.brought);
        inner.sync.last_write = Some(now);
        if synced {
            let count = found.brought;
            return Err(refusal(RemoveOldRefusal::NotCopied { count }));
        }
    }
    Ok(found.lost.into_values().collect())
}

/// Settles one record the vault in use does not open: from memory, which is newer than any
/// older folder, else from `file` of the older vault. All that opened there was carried before,
/// so what comes back now can be older than what was lost; a device's state is its own.
fn one(
    open: &mut Unlocked,
    (paths, file): (&Paths, &Path),
    (old, object): (Option<&Vault>, Object),
    confirmed: &[String],
    found: &mut Found,
) -> Result<(), AppError> {
    if rescue::again(open, &[object]) > 0 {
        found.brought += 1;
        return Ok(());
    }
    let Some(plain) = read_old(old, object, file)? else {
        let lost = found.lost.entry(object.id);
        lost.or_insert_with(|| entry(object, file, false));
        return Ok(());
    };
    if object.kind != ObjectKind::Device {
        let listed = entry(object, file, true);
        let agreed = confirmed.contains(&listed.id);
        found.lost.insert(object.id, listed);
        if !agreed {
            return Ok(());
        }
    }
    restore(open, paths, object, &plain)?;
    found.brought += 1;
    Ok(())
}

/// Refuses while a record that opens here, and that an older folder of the place still lists in
/// `going`, is not in the new folder of the place as it is here: not agreed yet, or damaged
/// there since ([`SyncInfo::failed_files`](crate::sync::SyncInfo)). A damaged one is marked to be
/// sent again, so the next round replaces it; a device writes its own state often enough.
///
/// # Errors
/// [`RemoveOldRefusal::NotCopied`] with the count; a sync state or file that does not read.
pub(super) fn refuse_unsent(
    manager: &SessionManager,
    going: &[Vec<RemoteEntry>],
) -> Result<(), AppError> {
    let mut state = SyncState::load(manager.paths.sync_state())?;
    let mut guard = manager.lock();
    let failed = guard.sync.failed_files.clone();
    let open = guard.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let listed: BTreeSet<&str> = going.iter().flatten().map(|it| it.path.as_str()).collect();
    let mut count = 0;
    for path in listed {
        let Some(object) = Object::parse(path).filter(|it| KINDS.contains(&it.kind)) else {
            continue;
        };
        if !opens(open.vault(), object)? {
            continue;
        }
        if object.kind != ObjectKind::Device && failed.iter().any(|it| it == path) {
            state.send_again(path)?;
        }
        let ours = fsx::read_optional(&manager.paths.vault().join(path));
        if matches!(ours, Ok(Some(bytes)) if !state.agrees(path, &bytes)) {
            count += 1;
        }
    }
    if count == 0 {
        return Ok(());
    }
    Err(refusal(RemoveOldRefusal::NotCopied { count }))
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
    if !open.fold(object) {
        return Err(VaultError::Damaged.into());
    }
    Ok(())
}

/// How the refusal lists `object`, whose file is `file`; `older` when an older version of it can
/// come back.
fn entry(object: Object, file: &Path, older: bool) -> LostImage {
    LostImage {
        id: Id::<()>::from_bytes(object.id).to_string(),
        bytes: std::fs::metadata(file).map_or(0, |meta| meta.len()),
        name: None,
        older,
        kind: if object.kind == ObjectKind::Page {
            LostKind::Page
        } else {
            LostKind::Other
        },
    }
}
