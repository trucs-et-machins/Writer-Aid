//! Versions set aside in `local/conflicts/` become visible pages once the vault is open.
//!
//! A file is removed only after its content is stored in the vault, and importing it again
//! after a crash adds nothing. Unreadable files are kept and counted for the UI.

use std::path::{Path, PathBuf};

use wa_domain::{Id, MarkRecord, PageRecord, PinRecord, RelationRecord, Timestamp};
use wa_sync::lineage::Lineage;
use wa_vault::{ObjectKind, fsx, named_vault, read_stored};

use super::keep::{self, Version};
use super::peek;
use crate::error::AppError;
use crate::load::Object;
use crate::paths::Paths;
use crate::session::follow::{images, kept_object, listed};
use crate::session::{Inner, Unlocked};

/// Imports every version set aside, and counts the ones that could not be read. Then
/// replaces the snapshots and marks of purged pages by their markers (ADR 0016, 0019):
/// after an unlock and after every round, so those that arrive after a purge go too.
pub(crate) fn import_kept(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    let files = match versions(&paths.kept()) {
        Ok(files) => files,
        Err(err) => {
            log::warn!("local/conflicts could not be listed: {err}");
            return;
        },
    };
    let pending = open.workspace.store().pending();
    let mut unreadable = 0_u32;
    for file in files {
        if file
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(images::is_image_file)
        {
            continue;
        }
        match import(open, paths, &file, now) {
            Ok(true) => {},
            Ok(false) if repaired(open, &file) => {},
            Ok(false) => unreadable = unreadable.saturating_add(1),
            Err(err) => log::warn!("a version set aside could not be imported yet: {err}"),
        }
    }
    open.unreadable = unreadable;
    sweep(open, now);
    if open.workspace.store().pending() != pending {
        inner.sync.last_write = Some(now);
    }
}

/// Replaces by markers what still belongs to purged pages.
fn sweep(open: &mut Unlocked, now: Timestamp) {
    if let Err(err) = open.workspace.purge_leftover_snapshots(now) {
        log::warn!("snapshots of purged pages wait for the next round: {err}");
    }
    if let Err(err) = open.workspace.marks().sweep(now) {
        log::warn!("marks of purged pages wait for the next round: {err}");
    }
    if let Err(err) = open.workspace.relations().sweep(now) {
        log::warn!("relationships of purged pages wait for the next round: {err}");
    }
    if let Err(err) = open.workspace.pins().sweep(now) {
        log::warn!("pins of purged pages wait for the next round: {err}");
    }
}

/// The `.wa` files in `folder`, sorted; none without the folder.
fn versions(folder: &Path) -> Result<Vec<PathBuf>, AppError> {
    let mut files = listed(folder)?;
    files.retain(|path| path.extension().is_some_and(|ext| ext == "wa"));
    files.sort();
    Ok(files)
}

/// Whether `file` is a damaged copy set aside after a good one took its place, or is no vault
/// file at all, while the object opens here: it stays, and nothing is missing.
fn repaired(open: &Unlocked, file: &Path) -> bool {
    let named = file.file_stem().and_then(|name| name.to_str());
    let junk =
        || fsx::read_optional(file).is_ok_and(|it| it.is_some_and(|it| named_vault(&it).is_none()));
    let damaged = named.is_some_and(|name| name.contains("-damaged")) || junk();
    damaged
        && kept_object(file).is_some_and(|it| {
            let id = Id::<()>::from_bytes(it.id);
            matches!(read_stored(open.vault(), it.kind, &id), Ok(Some(_)))
        })
}

/// Imports one file, then removes it; false if it is unreadable and stays.
///
/// A record nothing here holds is stored as it is, under its own id, so links to it still work
/// (WB-72): a missing file is no proof of a deletion. Nothing is decided against a version this
/// app does not understand. A version that the one in the vault is built on adds nothing. A
/// marker buries a live
/// page, relationship or mark, which is kept as a copy unless the marker is built on it.
fn import(
    open: &mut Unlocked,
    paths: &Paths,
    file: &Path,
    now: Timestamp,
) -> Result<bool, AppError> {
    let (Some(object), Some(sealed)) = (kept_object(file), fsx::read_optional(file)?) else {
        return Ok(false);
    };
    if object.kind == ObjectKind::Pin {
        return import_pin(open, paths, (object, file, &sealed), now);
    }
    let (version, Some(lineage)) = keep::read(open.vault(), object, &sealed) else {
        return Ok(false);
    };
    let (folder, name) = object.parts();
    let current = fsx::read_optional(&open.vault().dir().join(folder).join(name))?;
    if current.is_none() {
        return arrived(open, (object, file, &sealed), lineage);
    }
    let here = current.as_deref().unwrap_or_default();
    let (held, holds) = keep::read(open.vault(), object, here);
    if matches!(held, Version::Unknown) {
        return Ok(false);
    }
    if is_marker(&version) {
        if is_live(&held) {
            if !holds.is_some_and(|holds| lineage.covers(&holds)) {
                keep::keep(open, paths, (object, here, &sealed), now)?;
            }
            bury(open, object, now)?;
        }
    } else if !holds
        .is_some_and(|holds| holds.covers(&lineage) || holds.content() == lineage.content())
    {
        keep::keep(open, paths, (object, &sealed, here), now)?;
    }
    fsx::remove_optional(file)?;
    Ok(true)
}

/// Imports one pin set aside (ADR 0029). A pin nothing here holds is stored as it is, with its
/// lineage, so that a later version is judged against it. A pin the held one covers goes. A
/// live pin that lost stays set aside. A removal sets a live pin it did not see aside, then buries it;
/// a live pin the removal covers goes.
fn import_pin(
    open: &mut Unlocked,
    paths: &Paths,
    (object, file, sealed): (Object, &Path, &[u8]),
    now: Timestamp,
) -> Result<bool, AppError> {
    let (Version::Pin(record), Some(lineage)) = keep::read(open.vault(), object, sealed) else {
        return Ok(false);
    };
    let (folder, name) = object.parts();
    let current = fsx::read_optional(&open.vault().dir().join(folder).join(name))?;
    if current.is_none() {
        return arrived(open, (object, file, sealed), lineage);
    }
    let here = current.as_deref().unwrap_or_default();
    let (held, holds) = keep::read(open.vault(), object, here);
    if !matches!(held, Version::Pin(_)) {
        return Ok(false);
    }
    match &record {
        PinRecord::Live(_) => {
            if !holds.is_some_and(|holds| holds.covers(&lineage)) {
                keep::keep(open, paths, (object, sealed, here), now)?;
            }
        },
        PinRecord::Gone(_) => {
            let live = matches!(held, Version::Pin(PinRecord::Live(_)));
            if live && !holds.is_some_and(|holds| lineage.covers(&holds)) {
                keep::keep(open, paths, (object, here, sealed), now)?;
            }
            if live {
                bury(open, object, now)?;
            }
        },
    }
    fsx::remove_optional(file)?;
    Ok(true)
}

/// Stores a set-aside record that nothing here holds, as it is, and shows it in the open
/// workspace; the file goes once that is stored.
fn arrived(
    open: &mut Unlocked,
    (object, file, sealed): (Object, &Path, &[u8]),
    lineage: Lineage,
) -> Result<bool, AppError> {
    let Ok(Some(plain)) = peek::open_theirs(open.vault(), object, sealed) else {
        return Ok(false);
    };
    open.workspace
        .store_mut()
        .keep_version(object, &plain, lineage)
        .map_err(wa_api::ApiError::from)?;
    open.fold(object);
    fsx::remove_optional(file)?;
    Ok(true)
}

/// Whether `version` is the marker of a purged page, a removed relationship or a deleted mark.
const fn is_marker(version: &Version) -> bool {
    matches!(
        version,
        Version::Page(PageRecord::Gone(_))
            | Version::Relation(RelationRecord::Gone(_))
            | Version::Mark(MarkRecord::Gone(_))
    )
}

/// Whether `version` is a live page, relationship or mark.
const fn is_live(version: &Version) -> bool {
    matches!(
        version,
        Version::Page(PageRecord::Live(_))
            | Version::Relation(RelationRecord::Live(_))
            | Version::Mark(MarkRecord::Live(_))
    )
}

/// Writes the marker of `object` again over the live version that came back. Picture files are
/// not buried here (see the arm below).
fn bury(open: &mut Unlocked, object: Object, now: Timestamp) -> Result<(), AppError> {
    match object.kind {
        ObjectKind::Relation => open
            .workspace
            .relations()
            .bury(Id::from_bytes(object.id), now)?,
        ObjectKind::Mark => open
            .workspace
            .marks()
            .bury(Id::from_bytes(object.id), now)?,
        ObjectKind::Pin => open.workspace.pins().bury(Id::from_bytes(object.id), now)?,
        ObjectKind::Page | ObjectKind::Snapshot | ObjectKind::Device | ObjectKind::Secret => {
            open.workspace.bury(Id::from_bytes(object.id), now)?;
        },
        // Picture metadata and bytes never reach here: `keep::read` has no version for kinds 7
        // and 8, so `import` returns before a marker is buried. Sync installs them and `fold`
        // re-reads the held record; a write-once pair never goes to `local/conflicts`.
        ObjectKind::Attachment | ObjectKind::Blob => {},
    }
    Ok(())
}
