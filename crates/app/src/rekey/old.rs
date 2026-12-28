//! The older generations' folders after a re-key: their stubs kept in the sync place, the
//! late writes counted, and their removal once every device followed.

use std::collections::BTreeSet;

use wa_api::{ApiError, RekeyStatus, RemoteKind};
use wa_sync::{FORMAT_DIR, FORMAT3_DIR, Remote, Scope, SyncError, SyncState, Versioned};
use wa_vault::{Format, HEADER_FILE, Header, Moved, Vault};

mod here;

use super::{images, journal, place, status, text};
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::SessionManager;
use crate::session::follow::{PAGES_DONE, STALE};
use crate::sync::rekeyed::{self, generation};

/// After a format 3 round, while an older copy is here: writes each older generation's
/// stub again if the place lost it, and answers how many files changed in their folders
/// of the place since this device last synced them. Problems are logged: the round
/// itself went well.
pub(crate) fn after_round(manager: &SessionManager, remote: &mut dyn Remote) -> Option<u32> {
    let paths = &manager.paths;
    let older = paths.older();
    if paths.active() != Format::V3 || older.is_empty() {
        return None;
    }
    let current = rekeyed::local_header(paths).ok()?;
    let now = paths.slot();
    let mut waiting = 0_u32;
    for slot in &older {
        let Ok(old) = Vault::read_header(&slot.vault()) else {
            continue;
        };
        if let Err(err) = place::keep_stub_of(remote, (&slot.slot(), &old), (&now, &current)) {
            log::warn!("the stub of an older generation could not be checked: {err}");
        }
        if !slot.sync_state().is_file() {
            continue;
        }
        let state = SyncState::load(slot.sync_state()).ok()?;
        match Versioned::scoped(&mut *remote, rekeyed::scope_of(slot)).list() {
            Ok(listed) => {
                let changed = u32::try_from(state.changed_there(&listed)).unwrap_or(u32::MAX);
                waiting = waiting.saturating_add(changed);
            },
            Err(err) => {
                log::warn!("an older folder could not be listed: {err}");
                return None;
            },
        }
    }
    Some(waiting)
}

/// `rekey.remove_old`: removes every older generation's files from the sync place (their
/// stubs stay, so older versions still stop) and this device's older copies. `confirmed`
/// lists what is lost and the writer confirmed (images, pins, pages, other records);
/// `rekey.remove_old` passes none.
///
/// # Errors
/// Refused before the re-key is complete here, while what this device wrote under an old
/// key waits to be brought over, while a device in the list has not followed, or while an
/// record is kept aside, missing, or lost and not confirmed ([`images::check`], [`text`]).
pub(crate) fn remove_old(
    manager: &SessionManager,
    confirmed: &[String],
) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let rounds = manager.rounds();
    if paths.active() != Format::V3 || journal::load(paths).is_some() {
        return Err(AppError::invalid("finish the re-key first"));
    }
    if paths.local().join(STALE).is_file() && !paths.local().join(PAGES_DONE).is_file() {
        return Err(AppError::invalid(
            "what this device wrote under the old key is not brought over yet: sync first",
        ));
    }
    let remote_set = manager.lock().remote.kind != RemoteKind::None;
    if remote_set {
        refuse_behind(manager)?;
    }
    let older = paths.older();
    if remote_set {
        let status = crate::sync::round(manager, &rounds);
        if status.phase != wa_api::SyncPhase::Idle {
            return Err(AppError::invalid("sync must work to remove the old folder"));
        }
        keep_captures(manager)?;
        let mut remote = manager
            .lock()
            .live
            .take()
            .ok_or_else(|| AppError::invalid("sync must work to remove the old folder"))?;
        let checked = images::bring_across(manager, paths, &older)
            .and_then(|()| text::settle(manager, &older, true, confirmed))
            .and_then(|lost| {
                let told = (lost, confirmed);
                images::check(manager, paths, &older, Some(&mut *remote), told)
            });
        let removed = checked.and_then(|()| {
            let gone = images::removed(manager)?;
            remove_there(manager, &mut *remote, &older, (confirmed, &gone))
        });
        manager.lock().live = Some(remote);
        removed?;
    } else {
        keep_captures(manager)?;
        images::bring_across(manager, paths, &older)?;
        let lost = text::settle(manager, &older, false, confirmed)?;
        images::check(manager, paths, &older, None, (lost, confirmed))?;
    }
    for slot in &older {
        here::remove(slot)?;
    }
    log::info!("the older key generations' folders were removed");
    Ok(status(manager))
}

/// Moves the captures and long cuts still in the older slots to the slot in use (ADR 0030,
/// 0037). Only
/// after a round found that no other re-key won: the winner cannot open the slot in use.
fn keep_captures(manager: &SessionManager) -> Result<(), AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    crate::sealed::handover::to_current(open.vault(), &manager.paths)?;
    crate::cuts::carry::before_removal(open.vault(), &manager.paths)
}

/// Refuses while a device in the list has not followed the re-key. Without a sync place none can,
/// and only this device's own copy goes.
fn refuse_behind(manager: &SessionManager) -> Result<(), AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let list = open.workspace.devices().list();
    if let Some(behind) = list.devices.iter().find(|row| row.followed != Some(true)) {
        return Err(AppError::invalid(&format!(
            "{} has not unlocked with the new passphrase yet: its late writes could still be \
             in the old folder",
            behind.name
        )));
    }
    Ok(())
}

/// Deletes every file of the older generations' folders of the place but their headers,
/// once each one's stub there leads to the vault in use: older versions must still stop.
fn remove_there(
    manager: &SessionManager,
    remote: &mut dyn Remote,
    older: &[Paths],
    (confirmed, gone): (&[String], &BTreeSet<String>),
) -> Result<(), AppError> {
    let paths = &manager.paths;
    let current = rekeyed::local_header(paths)?;
    let now = paths.slot();
    for slot in older {
        if let Ok(old) = Vault::read_header(&slot.vault()) {
            place::keep_stub_of(remote, (&slot.slot(), &old), (&now, &current))?;
        }
    }
    let moved = moved_there(remote, &current)?;
    let kept_here = older
        .iter()
        .filter_map(|slot| Vault::read_header(&slot.vault()).ok());
    let unmoved = kept_here
        .map(|old| scope_named(&old))
        .any(|scope| !moved.contains(&scope));
    if unmoved {
        return Err(AppError::invalid(
            "the old folder of the sync place does not say the vault moved: nothing was removed",
        ));
    }
    let mut listings = Vec::with_capacity(moved.len());
    for scope in &moved {
        listings.push(Versioned::scoped(&mut *remote, scope.clone()).list()?);
    }
    images::refuse_unplaced(paths, remote, &listings, confirmed, gone)?;
    text::refuse_unsent(manager, &listings)?;
    for (scope, listed) in moved.into_iter().zip(listings) {
        let mut old = Versioned::scoped(&mut *remote, scope);
        for entry in listed {
            if entry.path != HEADER_FILE && !entry.unreadable {
                old.delete(&entry.path, &entry.rev)?;
            }
        }
    }
    Ok(())
}

/// The part of a place the generation `header` names holds its files in.
fn scope_named(header: &Header) -> Scope {
    match header.format() {
        Format::V2 => Scope::V2,
        Format::V3 => Scope::Later(generation(header.vault_id())),
    }
}

/// The older generations of the place whose stub leads to `current`, by their folders: the
/// stub in `v2/`, then each stub of the chain from `v3/vault.json`.
fn moved_there(remote: &mut dyn Remote, current: &Header) -> Result<Vec<Scope>, AppError> {
    let mut found = Vec::new();
    let mut path = format!("{FORMAT_DIR}/{HEADER_FILE}");
    let mut next = Some(format!("{FORMAT3_DIR}/{HEADER_FILE}"));
    for _hop in 0..64 {
        let bytes = match remote.get(&path) {
            Ok((bytes, _rev)) => Some(bytes),
            Err(SyncError::NotFound(_)) => None,
            Err(err) => return Err(err.into()),
        };
        let stub = bytes.as_deref().and_then(Moved::parse);
        if let Some(stub) = stub.filter(|stub| stub.leads_to(current)) {
            let v2 = path.starts_with(FORMAT_DIR);
            found.push(if v2 {
                Scope::V2
            } else {
                Scope::Later(generation(stub.vault_id()))
            });
            if !v2 {
                next = stub
                    .onward_id()
                    .filter(|id| *id != current.vault_id())
                    .map(|id| format!("{FORMAT3_DIR}/{}/{HEADER_FILE}", generation(id)));
            }
        } else if !path.starts_with(FORMAT_DIR) {
            break;
        }
        let Some(then) = next.take() else {
            break;
        };
        path = then;
    }
    Ok(found)
}
