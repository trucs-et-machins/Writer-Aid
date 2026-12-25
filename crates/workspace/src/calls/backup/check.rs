//! `export.check`: what a backup would leave out, counted from the open vault; writes nothing.

use wa_api::{BackupCheck, PictureState};
use wa_domain::{BackupCounts, ExportScope, Page, backup_counts};

use super::pins;
use crate::state::State;

/// The counts of the backup of `scope` as the export would write it.
pub(super) fn counts(state: &State, scope: &ExportScope) -> BackupCounts {
    backup_counts(&state.pages, &pins::live(state), scope)
}

/// Answers the check for the backup of `scope`.
pub(crate) fn check(state: &State, scope: &ExportScope) -> BackupCheck {
    let counts = counts(state, scope);
    BackupCheck {
        maps_without_image: counts.images_left_out,
        pins: counts.pins,
        images: 0,
    }
}

/// How many of `pages` are maps whose picture is not here: the backup never brings one.
pub(super) fn pictureless(state: &State, pages: &[Page]) -> u32 {
    let here = |image| {
        let fact = state.pictures.get(&image);
        fact.is_some_and(|fact| fact.state == PictureState::Here)
    };
    let missing = pages
        .iter()
        .filter_map(|page| page.meta.map.as_ref()?.image)
        .filter(|image| !here(*image))
        .count();
    u32::try_from(missing).unwrap_or(u32::MAX)
}
