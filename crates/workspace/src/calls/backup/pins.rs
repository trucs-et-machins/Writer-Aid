//! Pins in and out of the plain-text backup (ADR 0029, F-BK2), beside the reading marks.

use std::collections::BTreeMap;

use wa_api::ApiError;
use wa_domain::{BackupPin, PageId, Pin, Timestamp, rebind_pins, select_pins};

use crate::ctx::Ctx;
use crate::state::State;

/// Every live pin of the vault; the export keeps those on its pages.
pub(super) fn live(state: &State) -> Vec<&Pin> {
    state.pins.all().collect()
}

/// The pins read from a backup that `ids` maps, with new ids, and how many were left out. When
/// `on` is false (pins are switched off in this build) none is kept: all are counted as left out.
pub(super) fn rebound(
    pins: Vec<BackupPin>,
    ids: &BTreeMap<PageId, PageId>,
    now: Timestamp,
    on: bool,
) -> Result<(Vec<Pin>, usize), ApiError> {
    if !on {
        return Ok((Vec::new(), pins.len()));
    }
    let (ours, left) = select_pins(pins, ids);
    let pin_ids = super::new_ids(ours.iter().map(|pin| pin.id))?;
    Ok((rebind_pins(ours, ids, &pin_ids, now), left))
}

/// Writes the pins, after their pages.
pub(super) fn write(cx: &mut Ctx<'_>, pins: Vec<Pin>) -> Result<(), ApiError> {
    for pin in pins {
        cx.put_pin(pin)?;
    }
    Ok(())
}
