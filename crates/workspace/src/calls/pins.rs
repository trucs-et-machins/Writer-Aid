//! The pin calls (ADR 0029): saving and removing a pin, and the pins that point at a page.

use std::collections::BTreeMap;

use wa_api::{ApiError, MapPins, PinDraft, PinRef, PinRemove, PinSave};
use wa_domain::{PageId, PinId};

use super::maps::live_map;
use crate::ctx::Ctx;
use crate::pins::{PinDraft as Draft, remove_pin, save_pin, shown};
use crate::state::State;
use crate::text::title_key;

/// Saves a pin.
///
/// # Errors
/// The refusals of [`save_pin`], and the old-build refusal when it applies.
pub(crate) fn save(cx: &mut Ctx<'_>, call: PinSave) -> Result<PinId, ApiError> {
    let base = call.base.map(to_draft);
    save_pin(cx, to_draft(call.draft), call.id, base.as_ref())
}

/// Removes a pin, leaving its marker.
///
/// # Errors
/// `NotFound` for an unknown pin, [`ApiError::Conflict`] when it changed since the base, or a
/// storage failure.
pub(crate) fn remove(cx: &mut Ctx<'_>, call: PinRemove) -> Result<(), ApiError> {
    remove_pin(cx, call.id, &to_draft(call.base))
}

/// The shown pins that point at `page`, grouped by their live map, by title.
pub(crate) fn on_page(state: &State, page: PageId) -> Vec<MapPins> {
    let mut groups: BTreeMap<PageId, Vec<PinRef>> = BTreeMap::new();
    for id in state.pins.reverse.get(&page).into_iter().flatten() {
        let Some(pin) = state.pins.get(*id) else {
            continue;
        };
        if !shown(state, pin) {
            continue;
        }
        groups.entry(pin.map).or_default().push(PinRef {
            id: pin.id,
            label: pin.label.clone(),
            conflict: pin.conflict,
        });
    }
    let mut maps: Vec<MapPins> = groups
        .into_iter()
        .map(|(map, pins)| MapPins {
            map,
            map_title: live_map(state, map)
                .map_or_else(String::new, |found| found.meta.title.clone()),
            pins,
        })
        .collect();
    maps.sort_by_cached_key(|group| live_map(state, group.map).map(title_key));
    maps
}

/// The workspace's draft of an API draft.
fn to_draft(draft: PinDraft) -> Draft {
    Draft {
        map: draft.map,
        page: draft.page,
        x: draft.x,
        y: draft.y,
        label: draft.label,
    }
}
