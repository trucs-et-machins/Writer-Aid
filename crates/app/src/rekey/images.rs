//! What `rekey.remove_old` checks about images (ADR 0027), before any folder is removed.
//!
//! An image is known from the metadata in an older folder (a gone marker does not count),
//! or from a file set aside in an older or this `kept/`. The survey of what is known is in
//! [`survey()`]. An image is here when its metadata and its bytes both open in the new
//! generation. Then:
//! - an image not here, while an older copy opens, or an image here but not in the shared
//!   place, is refused without a way out: the next sync or start brings it across;
//! - an image not here and with no readable older copy is lost. It is listed, and the
//!   writer confirms the exact list (`rekey.remove_old_confirmed`); the confirmation is kept
//!   in this device's `local/`, never in the vault.
//!
//! The shared place is listed only when an image is known. PR 9 must connect the picture
//! states to this check and replace the name and marker reads in `survey`.

mod pin_check;
mod survey;

use std::collections::BTreeSet;

use wa_api::{ApiError, LostImage, RemoveOldRefusal};
use wa_domain::{AttachmentRecord, Id};
use wa_sync::{Remote, RemoteEntry, Versioned};

use wa_vault::fsx;

use crate::error::AppError;
use crate::paths::Paths;
use crate::session::SessionManager;
use crate::session::follow::{images, pins};
use crate::sync::rekeyed;
use pin_check::{Verdict, listed_here, verdict};
use survey::{CONFIRMED, older_copies, read_confirmed, survey};

/// The paths of the new generation's files in the sync place.
///
/// # Errors
/// Errors from the remote's listing.
pub(crate) fn shared_listing(
    remote: &mut dyn Remote,
    paths: &Paths,
) -> Result<Vec<String>, AppError> {
    let listed = Versioned::scoped(remote, rekeyed::scope_of(paths)).list()?;
    Ok(listed.into_iter().map(|entry| entry.path).collect())
}

/// Refuses with a typed reason while an image is not safe to lose; otherwise leaves every
/// file as it is. `remote` is the sync place, taken for the re-key; `None` without one.
///
/// # Errors
/// [`ApiError::RemoveOld`] with the reason; I/O errors; an older folder that cannot be read.
pub(crate) fn check(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
    remote: Option<&mut dyn Remote>,
    confirmed: &[String],
) -> Result<(), AppError> {
    let mut known = survey(manager, paths, older)?;
    known.extend(pin_check::survey(manager, paths, older)?);
    if known.is_empty() {
        return Ok(());
    }
    let shared = match remote {
        Some(remote) => Some(shared_listing(remote, paths)?),
        None => None,
    };
    let (mut waiting, mut lost) = (0_u32, Vec::new());
    for item in known {
        let there = shared.as_deref().map(|listed| listed_here(listed, &item));
        match verdict((item.here, there), item.old_copy) {
            Verdict::Done => {},
            Verdict::Waiting => waiting = waiting.saturating_add(1),
            Verdict::Lost => lost.push(item.image),
        }
    }
    if waiting > 0 {
        return Err(refusal(RemoveOldRefusal::NotCopied { count: waiting }));
    }
    confirm(paths, lost, confirmed)
}

/// Goes on when every lost image is confirmed, storing the confirmation; otherwise refuses
/// with the list still to confirm.
fn confirm(paths: &Paths, lost: Vec<LostImage>, confirmed: &[String]) -> Result<(), AppError> {
    let local = paths.local();
    let mut known = read_confirmed(&local)?;
    let pending: Vec<LostImage> = lost
        .into_iter()
        .filter(|image| !known.contains(&image.id))
        .collect();
    if pending.is_empty() {
        return Ok(());
    }
    let mut asked = confirmed.to_vec();
    let mut listed: Vec<String> = pending.iter().map(|image| image.id.clone()).collect();
    asked.sort();
    asked.dedup();
    listed.sort();
    if asked == listed {
        known.extend(confirmed.iter().cloned());
        known.sort();
        known.dedup();
        let bytes = serde_json::to_vec(&known).map_err(|_err| AppError::Malformed)?;
        fsx::write_atomic(&local.join(CONFIRMED), &bytes)?;
        return Ok(());
    }
    Err(refusal(RemoveOldRefusal::LostImages { images: pending }))
}

const fn refusal(reason: RemoveOldRefusal) -> AppError {
    AppError::Api(ApiError::RemoveOld(reason))
}

/// Refuses while an image in one of the older scopes of the place, which remove-old is about
/// to delete, is not in the new generation of the place by listing. An image the writer
/// confirmed lost, or that is kept here, is exempt. A picture of `removed` (a gone marker in the
/// vault in use) needs only its marker listed: a removal wins, so its bytes are not wanted.
/// No listing is made without such an image.
///
/// # Errors
/// [`RemoveOldRefusal::NotCopied`] with the count; listing errors.
pub(crate) fn refuse_unplaced(
    paths: &Paths,
    remote: &mut dyn Remote,
    going: &[Vec<RemoteEntry>],
    confirmed: &[String],
    removed: &BTreeSet<String>,
) -> Result<(), AppError> {
    let ids: BTreeSet<(bool, &str)> = going
        .iter()
        .flatten()
        .filter_map(|entry| image_id(&entry.path).or_else(|| pin_id(&entry.path)))
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let shared = shared_listing(remote, paths)?;
    let known = read_confirmed(&paths.local())?;
    let missing = ids
        .iter()
        .filter(|(_, id)| !confirmed.iter().chain(&known).any(|c| c == id))
        .filter(|(pin, id)| !placed(&shared, *pin, id))
        .filter(|(pin, id)| *pin || !(removed.contains(*id) && marked(&shared, id)))
        .count();
    match u32::try_from(missing) {
        Ok(count) if count > 0 => Err(refusal(RemoveOldRefusal::NotCopied { count })),
        _ => Ok(()),
    }
}

/// The ids, as text, of the images a re-key left out; logs only their count.
pub(crate) fn skipped_ids(raw: &[[u8; 16]]) -> Vec<String> {
    if !raw.is_empty() {
        log::warn!(
            "re-key left {} image(s) out: damaged or missing here",
            raw.len()
        );
    }
    raw.iter()
        .map(|id| Id::<()>::from_bytes(*id).to_string())
        .collect()
}

/// The id of an image file of the place, from `attachments/<id>.wa` or `blobs/<id>.wa`.
fn image_id(path: &str) -> Option<(bool, &str)> {
    path.strip_prefix("attachments/")
        .or_else(|| path.strip_prefix("blobs/"))?
        .strip_suffix(".wa")
        .map(|id| (false, id))
}

/// The id, as text, of a pin file of the place (`pins/<id>.wa`), marked as a pin.
fn pin_id(path: &str) -> Option<(bool, &str)> {
    path.strip_prefix("pins/")?
        .strip_suffix(".wa")
        .map(|id| (true, id))
}

/// Whether the new generation's listing holds the file of an image (both files) or of a pin.
fn placed(listed: &[String], pin: bool, id: &str) -> bool {
    if pin {
        listed.iter().any(|p| p == &format!("pins/{id}.wa"))
    } else {
        both_in(listed, id)
    }
}

/// Whether a listing holds the metadata file of the image `id`.
fn marked(listed: &[String], id: &str) -> bool {
    listed.iter().any(|p| p == &format!("attachments/{id}.wa"))
}

/// Whether a listing holds both files of the image `id`.
fn both_in(listed: &[String], id: &str) -> bool {
    listed.iter().any(|p| p == &format!("attachments/{id}.wa"))
        && listed.iter().any(|p| p == &format!("blobs/{id}.wa"))
}

/// The ids, as text, of the pictures the vault in use holds as gone markers.
///
/// # Errors
/// [`ApiError::Locked`].
pub(crate) fn removed(manager: &SessionManager) -> Result<BTreeSet<String>, AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let records = crate::attachments::read_records(open.vault());
    Ok(records
        .iter()
        .filter(|(_, record)| matches!(record, AttachmentRecord::Gone(_)))
        .map(|(id, _)| Id::<()>::from_bytes(*id).to_string())
        .collect())
}

/// Brings across, before the check, what the older folders hold and the new generation does
/// not open: a copy damaged here is set aside and written again from the older copy. A
/// read or write that fails refuses without a way out; an unreadable older copy is left to
/// the check, which lists it as lost.
///
/// # Errors
/// [`ApiError::Locked`]; [`RemoveOldRefusal::NotCopied`] for failed reads or writes.
pub(crate) fn bring_across(
    manager: &SessionManager,
    paths: &Paths,
    older: &[Paths],
) -> Result<(), AppError> {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let mut total = images::Carried::default();
    for (old, kept) in older_copies(open.vault(), older)? {
        total.add(images::carry(
            &old,
            open.vault(),
            (&kept, &paths.kept()),
            &images::IMAGE_KINDS,
        ));
        total.add(pins::carry(&old, open.vault(), &kept, &paths.kept()));
    }
    open.pass_done(total.written, &total.rewritten);
    pins::show_all(open, now);
    if total.failed > 0 {
        return Err(refusal(RemoveOldRefusal::NotCopied {
            count: total.failed,
        }));
    }
    Ok(())
}
