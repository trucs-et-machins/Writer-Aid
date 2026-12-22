//! What `rekey.remove_old` checks about images (ADR 0027), before any folder is removed.
//!
//! Refused while an older folder's `kept/` holds an attachment or a blob, and while an
//! image this device knows is not in the new generation here and in the shared place.
//! An image is known from its metadata in an older folder; a gone marker does not count,
//! and a record that cannot be opened counts as live, without a name. PR 9 (metadata
//! parsing and the picture states) must replace the name and marker reads below. Images
//! lost everywhere or unreadable are listed; the writer confirms the exact list, and the
//! confirmation is kept in this device's `local/`, never in the vault.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;
use wa_api::{ApiError, LostImage, RemoveOldRefusal};
use wa_domain::Id;
use wa_sync::{Remote, Versioned};
use wa_vault::{
    ObjectKind, Vault, VaultError, fsx, has_stored, open_previous, read_stored, stored_ids,
};

use crate::error::AppError;
use crate::paths::Paths;
use crate::session::SessionManager;
use crate::sync::rekeyed;

/// The images the writer confirmed as lost, in this device's `local/` (a JSON list of ids).
const CONFIRMED: &str = "lost-images.json";

/// The ids of the files in the sync place's new generation, as paths relative to it.
pub(crate) fn shared_listing(
    remote: &mut dyn Remote,
    paths: &Paths,
) -> Result<Vec<String>, AppError> {
    let listed = Versioned::scoped(remote, rekeyed::scope_of(paths)).list()?;
    Ok(listed.into_iter().map(|entry| entry.path).collect())
}

/// Refuses with a typed reason when an image is kept aside or missing; otherwise leaves
/// every file as it is. `shared` is the new generation's listing in the place, `None`
/// without a remote; `acknowledged` is the exact list of lost images the writer confirmed.
///
/// # Errors
/// [`ApiError::RemoveOld`] with the reason; I/O or unreadable older folders.
pub(crate) fn check(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
    shared: Option<&[String]>,
    acknowledged: &[String],
) -> Result<(), AppError> {
    for slot in older {
        if kept_holds_images(&slot.kept())? {
            return Err(refusal(RemoveOldRefusal::KeptHere));
        }
    }
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let known = known_images(open.vault(), older)?;
    let (mut not_copied, mut lost) = (0_u32, Vec::new());
    for (id, image) in known {
        let here = has_stored(open.vault(), ObjectKind::Attachment, &id)?
            && has_stored(open.vault(), ObjectKind::Blob, &id)?;
        let there = shared.map(|listed| both_listed(listed, &id));
        match (here, there) {
            (true, None | Some(true)) => {},
            (false, Some(true)) | (true, Some(false)) => not_copied = not_copied.saturating_add(1),
            (false, None | Some(false)) => lost.push(image),
        }
    }
    if not_copied > 0 {
        return Err(refusal(RemoveOldRefusal::NotCopied { count: not_copied }));
    }
    let local = paths.local();
    let confirmed = read_confirmed(&local)?;
    let pending: Vec<LostImage> = lost
        .into_iter()
        .filter(|image| !confirmed.contains(&image.id))
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let asked: Vec<&String> = acknowledged.iter().collect();
    let listed: Vec<&String> = pending.iter().map(|image| &image.id).collect();
    if sorted_eq(&asked, &listed) {
        let mut all = confirmed;
        all.extend(acknowledged.iter().cloned());
        all.sort();
        all.dedup();
        write_confirmed(&local, &all)?;
        return Ok(());
    }
    Err(refusal(RemoveOldRefusal::LostImages { images: pending }))
}

const fn refusal(reason: RemoveOldRefusal) -> AppError {
    AppError::Api(ApiError::RemoveOld(reason))
}

/// Whether `kept` holds a file of an attachment or a blob, set aside by a catch-up.
fn kept_holds_images(kept: &Path) -> Result<bool, AppError> {
    let entries = match fs::read_dir(kept) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    for entry in entries {
        let name = entry?.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("attachments-") || name.starts_with("blobs-") {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The images known from the older folders' metadata, by raw id, with their sizes.
fn known_images(
    current: &Vault,
    older: &[Paths],
) -> Result<BTreeMap<[u8; 16], LostImage>, AppError> {
    let mut known = BTreeMap::new();
    for slot in older {
        if !slot
            .vault()
            .join(ObjectKind::Attachment.folder().unwrap_or_default())
            .is_dir()
        {
            continue;
        }
        let header = Vault::read_header(&slot.vault())?;
        let old = open_previous(current, &slot.vault(), header.vault_id()).map_err(|_err| {
            AppError::invalid("an older folder could not be read: nothing was removed")
        })?;
        for id in stored_ids(&old, ObjectKind::Attachment)? {
            if let Some(image) = image_of(&old, &id)? {
                known.entry(id).or_insert(image);
            }
        }
    }
    Ok(known)
}

/// The image one metadata file describes; `None` for a gone marker or a missing file.
fn image_of(old: &Vault, id: &[u8; 16]) -> Result<Option<LostImage>, AppError> {
    let object = Id::<()>::from_bytes(*id);
    let (name, live) = match read_stored(old, ObjectKind::Attachment, &object) {
        Ok(Some(plain)) => match serde_json::from_slice::<Value>(&plain) {
            Ok(json) => (
                json.get("name").and_then(Value::as_str).map(str::to_owned),
                json.get("state").and_then(Value::as_str) != Some("gone"),
            ),
            Err(_) => (None, true),
        },
        Ok(None) => return Ok(None),
        Err(VaultError::Damaged) => (None, true),
        Err(err) => return Err(err.into()),
    };
    if !live {
        return Ok(None);
    }
    let blob = old
        .dir()
        .join(ObjectKind::Blob.folder().unwrap_or_default())
        .join(format!("{object}.wa"));
    let bytes = fs::metadata(blob).map_or(0, |meta| meta.len());
    Ok(Some(LostImage {
        id: object.to_string(),
        bytes,
        name,
    }))
}

/// Whether the place's listing holds both the metadata and the blob of `id`.
fn both_listed(listed: &[String], id: &[u8; 16]) -> bool {
    let name = format!("{}.wa", Id::<()>::from_bytes(*id));
    let has = |folder: &str| listed.contains(&format!("{folder}/{name}"));
    has("attachments") && has("blobs")
}

fn sorted_eq(left: &[&String], right: &[&String]) -> bool {
    let (mut left, mut right) = (left.to_vec(), right.to_vec());
    left.sort();
    right.sort();
    left.dedup();
    right.dedup();
    left == right
}

/// The confirmed ids, empty when none were confirmed.
fn read_confirmed(local: &Path) -> Result<Vec<String>, AppError> {
    match fsx::read_optional(&local.join(CONFIRMED))? {
        Some(bytes) => serde_json::from_slice(&bytes).map_err(|_err| AppError::Malformed),
        None => Ok(Vec::new()),
    }
}

fn write_confirmed(local: &Path, ids: &[String]) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(ids).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&local.join(CONFIRMED), &bytes)?;
    Ok(())
}
