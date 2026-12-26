//! Staging the new vault, and what it had to leave out (WB-72): a damaged file never stops a
//! re-key. What the open session still holds of one is written again first; the rest is kept
//! in the journal by path, never by title, and its file stays in the older folder.

use std::sync::MutexGuard;

use secrecy::SecretString;
use wa_api::LeftOut;
use wa_domain::{Id, VaultId};
use wa_vault::{Skipped, Vault, rekey_report};

use super::journal::{self, Journal};
use super::run::send_first;
use crate::error::AppError;
use crate::load::Object;
use crate::session::SessionManager;
use crate::session::follow::images::IMAGE_KINDS;

/// Makes the new vault of `old` in the stage, under `new`, and the journal that names it.
///
/// # Errors
/// Those of [`rekey_report`] and [`send_first`].
pub(super) fn make(
    manager: &SessionManager,
    old: &Vault,
    new: &SecretString,
    rounds: &MutexGuard<'_, ()>,
) -> Result<Journal, AppError> {
    let (mut vault_id, mut skipped) = copy(manager, old, new)?;
    if write_again(manager, &skipped) > 0 {
        send_first(manager, rounds)?;
        (vault_id, skipped) = copy(manager, old, new)?;
    }
    if !skipped.is_empty() {
        log::warn!(
            "re-key left {} files out: damaged or missing here",
            skipped.len()
        );
    }
    let total = journal::files(&journal::stage(&manager.paths))?
        .len()
        .saturating_sub(1);
    Ok(Journal {
        vault_id,
        total: count(total),
        switching: false,
        words: false,
        skipped: images(&skipped),
        left_out: records(&skipped),
    })
}

/// Stages a copy from nothing.
fn copy(
    manager: &SessionManager,
    old: &Vault,
    new: &SecretString,
) -> Result<(VaultId, Vec<Skipped>), AppError> {
    let paths = &manager.paths;
    journal::drop_stage(paths)?;
    let done = rekey_report(old, &journal::stage(paths), new, manager.fence.kdf()?)?;
    Ok((done.vault.vault_id(), done.skipped))
}

/// Saves again what the open session still holds of the files left out; how many it saved.
fn write_again(manager: &SessionManager, skipped: &[Skipped]) -> usize {
    let mut inner = manager.lock();
    let Some(open) = inner.session.unlocked_mut() else {
        return 0;
    };
    let saved = skipped
        .iter()
        .filter_map(|(kind, id)| Some((kind.folder()?, *id)))
        .filter(
            |(folder, id)| match open.workspace.write_again(folder, *id) {
                Ok(saved) => saved,
                Err(err) => {
                    log::warn!("a damaged file could not be written again: {err}");
                    false
                },
            },
        )
        .count();
    if saved > 0 {
        log::info!("{saved} damaged files were written again from the open vault");
    }
    saved
}

/// The ids, as text and without repeats, of the images among `skipped`.
fn images(skipped: &[Skipped]) -> Vec<String> {
    let mut ids: Vec<String> = skipped
        .iter()
        .filter(|(kind, _id)| IMAGE_KINDS.contains(kind))
        .map(|(_kind, id)| Id::<()>::from_bytes(*id).to_string())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// The vault paths of everything else among `skipped`.
fn records(skipped: &[Skipped]) -> Vec<String> {
    skipped
        .iter()
        .filter(|(kind, _id)| !IMAGE_KINDS.contains(kind))
        .map(|&(kind, id)| {
            let (folder, name) = Object { kind, id }.parts();
            format!("{folder}/{name}")
        })
        .collect()
}

/// How many pages, pins and other records the paths `left_out` name.
pub(super) fn counts(left_out: &[String]) -> LeftOut {
    let of = |folder: &str| {
        let in_folder = left_out.iter().filter(|path| path.starts_with(folder));
        count(in_folder.count())
    };
    let (pages, pins) = (of("pages/"), of("pins/"));
    let all = count(left_out.len());
    LeftOut {
        pages,
        pins,
        other: all.saturating_sub(pages).saturating_sub(pins),
    }
}

fn count(files: usize) -> u32 {
    u32::try_from(files).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use wa_api::LeftOut;
    use wa_vault::ObjectKind;

    use super::{counts, images, records};

    #[test]
    fn a_picture_counts_once_and_everything_else_by_its_folder() {
        let skipped = vec![
            (ObjectKind::Page, [1; 16]),
            (ObjectKind::Snapshot, [2; 16]),
            (ObjectKind::Mark, [3; 16]),
            (ObjectKind::Attachment, [4; 16]),
            (ObjectKind::Blob, [4; 16]),
            (ObjectKind::Pin, [5; 16]),
        ];
        assert_eq!(images(&skipped).len(), 1, "two files, one picture");
        let left_out = LeftOut {
            pages: 1,
            pins: 1,
            other: 2,
        };
        assert_eq!(counts(&records(&skipped)), left_out);
        assert_eq!(counts(&[]), LeftOut::default());
    }
}
