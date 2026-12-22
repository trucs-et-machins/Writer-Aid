//! The survey of images this device knows, and where each stands in the new generation.

mod kept;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use wa_api::{ApiError, LostImage};
use wa_domain::{AttachmentRecord, Id, read_name};
use wa_vault::{
    ObjectKind, Vault, VaultError, fsx, open_previous, read_kept, read_stored, stored_ids,
};

use super::pin_check::Kind;
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::SessionManager;
use kept::{kept_ids, set_aside};

/// The lost images the writer confirmed, in this device's `local/` (a JSON list of ids).
pub(super) const CONFIRMED: &str = "lost-images.json";

/// One image this device knows, and where it stands.
pub(super) struct Known {
    /// The raw id.
    pub(super) id: [u8; 16],
    /// What the refusal lists if it is lost.
    pub(super) image: LostImage,
    /// Whether its metadata and bytes open in the new generation.
    pub(super) here: bool,
    /// Whether an older folder or set-aside file holds bytes that open.
    pub(super) old_copy: bool,
    /// Whether this is an image or a pin (ADR 0029).
    pub(super) kind: Kind,
}

/// The images known here and whether each is here, and whether an older copy opens.
pub(super) fn survey(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
) -> Result<Vec<Known>, AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let current = open.vault();
    let copies = older_copies(current, older)?;
    let mut ids: BTreeMap<[u8; 16], LostImage> = BTreeMap::new();
    let mut gone: BTreeSet<[u8; 16]> = BTreeSet::new();
    for (old, _) in &copies {
        for id in stored_ids(old, ObjectKind::Attachment)? {
            match image_of(old, &id)? {
                Some(image) => {
                    ids.entry(id).or_insert(image);
                },
                None => {
                    gone.insert(id);
                },
            }
        }
    }
    for (_, kept) in &copies {
        for id in kept_ids(kept).into_iter().chain(kept_ids(&paths.kept())) {
            if !gone.contains(&id) {
                ids.entry(id).or_insert_with(|| unknown_image(id));
            }
        }
    }
    let orphans = orphan_blobs(&copies, &gone, &mut ids)?;
    let mut known = Vec::new();
    for (id, mut image) in ids {
        let here = if orphans.contains(&id) {
            opens(current, ObjectKind::Blob, &id, None)?
        } else {
            opens(current, ObjectKind::Attachment, &id, None)?
                && opens(current, ObjectKind::Blob, &id, None)?
        };
        let old_copy = old_copy(&copies, &id, &mut image)?;
        known.push(Known {
            id,
            image,
            here,
            old_copy,
            kind: Kind::Image,
        });
    }
    Ok(known)
}

/// Whether an older folder or its `kept/` holds an image; older folders with none are not
/// opened at all.
pub(super) fn holds_images(slot: &Paths) -> Result<bool, AppError> {
    let vault = slot.vault();
    let folder = |name: &str| folder_present(&vault.join(name));
    Ok(folder("attachments")? || folder("blobs")? || !kept_ids(&slot.kept()).is_empty())
}

/// Whether `path` is a folder. A missing one is `false`; anything else that is not a folder, or
/// that cannot be read, refuses, so an older folder is never skipped in silence.
pub(super) fn folder_present(path: &Path) -> Result<bool, AppError> {
    match fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        _ => Err(AppError::invalid(
            "an older folder could not be read: nothing was removed",
        )),
    }
}

/// An image known only from a file set aside: no name, no size yet.
fn unknown_image(id: [u8; 16]) -> LostImage {
    LostImage {
        id: Id::<()>::from_bytes(id).to_string(),
        bytes: 0,
        name: None,
    }
}

/// The image one metadata file describes; `None` for a gone marker.
fn image_of(old: &Vault, id: &[u8; 16]) -> Result<Option<LostImage>, AppError> {
    let object = Id::<()>::from_bytes(*id);
    let (name, live) = match read_stored(old, ObjectKind::Attachment, &object) {
        Ok(Some(plain)) => match AttachmentRecord::read(&plain) {
            Ok(record) => (record.name().map(str::to_owned), !record.is_gone()),
            Err(_) => (read_name(&plain), true),
        },
        Ok(None) | Err(VaultError::Damaged) => (None, true),
        Err(err) => return Err(err.into()),
    };
    let bytes = blob_len(&old.dir().join("blobs"), &object);
    Ok(live.then(|| LostImage {
        id: object.to_string(),
        bytes,
        name,
    }))
}

/// Whether `vault` opens the file of `id` of `kind` (at `path`, or its own folder).
fn opens(
    vault: &Vault,
    kind: ObjectKind,
    id: &[u8; 16],
    path: Option<&Path>,
) -> Result<bool, AppError> {
    let object = Id::<()>::from_bytes(*id);
    let at = match path {
        Some(path) => path.to_path_buf(),
        None => vault
            .dir()
            .join(kind.folder().unwrap_or_default())
            .join(format!("{object}.wa")),
    };
    match read_kept(vault, kind, &object, &at) {
        Ok(found) => Ok(found.is_some()),
        Err(VaultError::Damaged) => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// The blobs of the older folders that no metadata names (ADR 0027): a blob can arrive before
/// its metadata. They are added to `ids` and returned, so each one is checked like an image.
fn orphan_blobs(
    copies: &[(Vault, PathBuf)],
    gone: &BTreeSet<[u8; 16]>,
    ids: &mut BTreeMap<[u8; 16], LostImage>,
) -> Result<BTreeSet<[u8; 16]>, AppError> {
    let mut orphans = BTreeSet::new();
    for (old, _) in copies {
        for id in stored_ids(old, ObjectKind::Blob)? {
            if !gone.contains(&id) && !ids.contains_key(&id) {
                orphans.insert(id);
                ids.insert(id, unknown_image(id));
            }
        }
    }
    Ok(orphans)
}

/// Whether an older folder or set-aside file holds bytes of `id` that open; the size of
/// those bytes goes in `image` when it has none yet.
fn old_copy(
    copies: &[(Vault, PathBuf)],
    id: &[u8; 16],
    image: &mut LostImage,
) -> Result<bool, AppError> {
    let mut found = false;
    let (mut has_metadata, mut metadata_opens) = (false, false);
    for (old, kept) in copies {
        if old.holds_file(ObjectKind::Attachment, &Id::<()>::from_bytes(*id)) {
            has_metadata = true;
            metadata_opens |= opens(old, ObjectKind::Attachment, id, None)?;
        }
        if opens(old, ObjectKind::Blob, id, None)? {
            found = true;
        }
        for file in set_aside(kept, id) {
            found |= opens(old, ObjectKind::Blob, id, Some(&file))?;
        }
    }
    if image.bytes == 0 {
        image.bytes = copies
            .iter()
            .map(|(old, _)| blob_len(&old.dir().join("blobs"), &Id::<()>::from_bytes(*id)))
            .max()
            .unwrap_or(0);
    }
    Ok(found && (!has_metadata || metadata_opens))
}

/// The length of the blob file of `object` in `folder`, 0 if none.
fn blob_len(folder: &Path, object: &Id<()>) -> u64 {
    fs::metadata(folder.join(format!("{object}.wa"))).map_or(0, |meta| meta.len())
}

/// Whether the place's listing holds both the metadata and the blob of `id`.
pub(super) fn both_listed(listed: &[String], id: &[u8; 16]) -> bool {
    let name = format!("{}.wa", Id::<()>::from_bytes(*id));
    let has = |folder: &str| listed.contains(&format!("{folder}/{name}"));
    has("attachments") && has("blobs")
}

/// The confirmed ids, empty when none were confirmed.
pub(super) fn read_confirmed(local: &Path) -> Result<Vec<String>, AppError> {
    match fsx::read_optional(&local.join(CONFIRMED))? {
        Some(bytes) => serde_json::from_slice(&bytes).map_err(|_err| AppError::Malformed),
        None => Ok(Vec::new()),
    }
}

/// The older folders that hold images, opened under their keys, with their `kept/`.
pub(super) fn older_copies(
    current: &Vault,
    older: &[Paths],
) -> Result<Vec<(Vault, PathBuf)>, AppError> {
    let mut copies = Vec::new();
    for slot in older {
        if !holds_images(slot)? {
            continue;
        }
        let header = Vault::read_header(&slot.vault())?;
        let old = open_previous(current, &slot.vault(), header.vault_id()).map_err(|_err| {
            AppError::invalid("an older folder could not be read: nothing was removed")
        })?;
        copies.push((old, slot.kept()));
    }
    Ok(copies)
}
