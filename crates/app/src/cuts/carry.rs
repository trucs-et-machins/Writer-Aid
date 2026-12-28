//! Moving the jar across a re-key (ADR 0020, 0026): each cut is sealed for the new key, read
//! back and compared, and only then deleted under the old one. A stop at any point leaves it
//! in at least one place; found in both, the newer place wins.

use std::fs;
use std::io;
use std::sync::Arc;

use wa_domain::{Cut, CutId};
use wa_vault::{Vault, open_previous};

use super::files::{Shelf, cut_in, plain_of};
use crate::error::AppError;
use crate::paths::Paths;
use crate::session::follow::losing_base;

/// Why this device cannot follow a rival re-key yet.
const STRANDED: &str = "long cuts kept on this device wait for the passphrase used before the \
     re-key: unlock once with it, then with the new one";
/// Why the older slots cannot go yet.
const KEPT: &str = "a long cut kept under the old key could not be moved to the new one: nothing \
     was removed. Free some space, then try again";

/// The key that opens `slot`, for the open `vault` of `paths`: itself, or the older key it
/// keeps; `None` if it keeps none for that slot.
pub(super) fn key_of(vault: &Arc<Vault>, paths: &Paths, slot: &Paths) -> Option<Arc<Vault>> {
    if slot.slot() == paths.slot() {
        return Some(Arc::clone(vault));
    }
    older_key(vault, slot).ok().map(Arc::new)
}

fn older_key(vault: &Vault, slot: &Paths) -> Result<Vault, AppError> {
    let id = Vault::read_header(&slot.vault())?.vault_id();
    Ok(open_previous(vault, &slot.vault(), id)?)
}

/// Moves what the older slots hold to the slot in use, open as `vault`. What cannot be moved
/// stays, is still read there, and is tried again at the next unlock.
pub(super) fn to_current(vault: &Vault, paths: &Paths) {
    let into = Shelf::of(&paths.at(paths.slot()));
    for older in paths.older() {
        let from = Shelf::of(&older);
        match older_key(vault, &older) {
            Ok(key) => {
                move_days((&key, &from), (vault, &into));
                report(move_cuts((&key, &from), (vault, &into), false));
            },
            Err(err) if from.files().is_ok_and(|files| !files.is_empty()) => {
                log::warn!("kept cuts of an older key stay: {err}");
            },
            Err(_nothing_there) => {},
        }
    }
}

fn report(moved: io::Result<usize>) {
    match moved {
        Ok(0) => {},
        Ok(stayed) => log::warn!("{stayed} kept cuts stay under an older key"),
        Err(err) => log::warn!("the kept cuts of an older key could not be listed: {err}"),
    }
}

/// Before the older slots go: moves everything they hold to the slot in use, files that do
/// not open too, as they are.
///
/// # Errors
/// The disk's, or [`KEPT`] if one could not be moved: then no older slot may go.
pub(crate) fn before_removal(vault: &Vault, paths: &Paths) -> Result<(), AppError> {
    to_current(vault, paths);
    let into = Shelf::of(&paths.at(paths.slot()));
    for older in paths.older() {
        let from = Shelf::of(&older);
        let key = older_key(vault, &older).ok();
        for (id, _path) in from.files()? {
            let opens = match &key {
                Some(key) => from.plain(key, id)?.is_some(),
                None => false,
            };
            if opens || set_aside(&from, &into, id).is_err() {
                return Err(AppError::invalid(KEPT));
            }
        }
    }
    Ok(())
}

/// The slots a rival re-key leaves behind, oldest first: the one in use, and the older ones
/// that came after `base`, where a move that failed can have left cuts. The winner holds no
/// key of any of them.
fn losing_slots(paths: &Paths, base: Option<&Paths>) -> Vec<Paths> {
    let header = |slot: &Paths| Vault::read_header(&slot.vault()).ok();
    let base = base.and_then(header);
    let after_base = |slot: &Paths| {
        let (Some(base), Some(this)) = (&base, header(slot)) else {
            return false;
        };
        this.follows(base.vault_id(), base.key_check())
    };
    let mut slots: Vec<Paths> = paths.older().into_iter().filter(after_base).collect();
    slots.reverse();
    slots.push(paths.at(paths.slot()));
    slots
}

/// While a rival re-key won over the generation open as `vault`: moves its cuts to the older
/// slot whose key the winner holds. What cannot be moved stays, and holds the device back
/// from following ([`refuse_stranded`]) until a later try works.
pub(crate) fn to_base(vault: &Arc<Vault>, paths: &Paths) {
    let Ok(Some(base)) = losing_base(paths) else {
        return;
    };
    let into = Shelf::of(&base);
    let Ok(new) = older_key(vault, &base) else {
        log::warn!("the kept cuts could not be moved for the winning re-key: no key for it");
        return;
    };
    for slot in losing_slots(paths, Some(&base)) {
        let from = Shelf::of(&slot);
        if from.files().is_ok_and(|files| files.is_empty()) {
            continue;
        }
        let Some(old) = key_of(vault, paths, &slot) else {
            log::warn!("kept cuts of a losing generation stay: no key for them");
            continue;
        };
        if let Some(days) = from.days(&old)
            && let Err(err) = into.write_days(&new, &days)
        {
            log::warn!("the days of the kept cuts could not be moved: {err}");
        }
        report(move_cuts((&old, &from), (&new, &into), true));
    }
}

/// Refuses to leave the slot in use for a rival re-key while cuts wait in it, or in another
/// the winner has no key for.
///
/// # Errors
/// [`STRANDED`] if one waits there; the disk's errors.
pub(crate) fn refuse_stranded(paths: &Paths) -> Result<(), AppError> {
    let base = losing_base(paths)?;
    for slot in losing_slots(paths, base.as_ref()) {
        if !Shelf::of(&slot).files()?.is_empty() {
            return Err(AppError::invalid(STRANDED));
        }
    }
    Ok(())
}

/// Carries the count of days over, unless the new slot has one.
fn move_days((old, from): (&Vault, &Shelf), (new, into): (&Vault, &Shelf)) {
    if into.days(new).is_some() {
        return;
    }
    if let Some(days) = from.days(old)
        && let Err(err) = into.write_days(new, &days)
    {
        log::warn!("the days of the kept cuts could not be moved: {err}");
    }
}

/// Moves each cut of `from` to `into`; how many stayed. With `to_winner`, `from` is the newer
/// place and a file that does not open moves too; else the version in `into` is the newer one.
fn move_cuts(
    (old, from): (&Vault, &Shelf),
    (new, into): (&Vault, &Shelf),
    to_winner: bool,
) -> io::Result<usize> {
    let today = into.days(new).map(|days| days.today());
    let mut stayed = 0_usize;
    for (id, _path) in from.files()? {
        let moved = match from.plain(old, id) {
            Ok(Some(plain)) => {
                let newer_there = !to_winner && matches!(into.plain(new, id), Ok(Some(_)));
                let done = newer_there || move_one(&plain, today, (new, into, id)).is_ok();
                done && from.remove(id).is_ok()
            },
            Ok(None) => to_winner && set_aside(from, into, id).is_ok(),
            Err(_disk) => false,
        };
        stayed = stayed.saturating_add(usize::from(!moved));
    }
    Ok(stayed)
}

/// Seals what a cut's file holds for `new`. A cut is never younger than day `today` of the
/// count there; what a newer version wrote is moved as it is.
fn move_one(
    plain: &[u8],
    today: Option<u32>,
    (new, into, id): (&Vault, &Shelf, CutId),
) -> Result<(), AppError> {
    let early = cut_in(plain).filter(|cut| today.is_some_and(|today| cut.day > today));
    match early {
        Some(cut) => {
            let day = today.unwrap_or(cut.day);
            into.put_plain(new, id, &plain_of(Cut { day, ..cut })?)
        },
        None => into.put_plain(new, id, plain),
    }
}

/// Moves a file that does not open as it is, under a name `into` does not have yet.
fn set_aside(from: &Shelf, into: &Shelf, id: CutId) -> io::Result<()> {
    let mut to = into.file(id);
    if to.symlink_metadata().is_ok() {
        to = into.file(CutId::random().map_err(io::Error::other)?);
    }
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(from.file(id), to)
}
