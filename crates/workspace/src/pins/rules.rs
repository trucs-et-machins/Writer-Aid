//! Saving and removing a pin, and when a pin is shown (ADR 0029, with the base rule of ADR 0018).

use wa_api::{ApiError, PageGone, PinRefusal};
use wa_domain::{Extra, LABEL_MAX, PINS_PER_MAP_MAX, POSITION_MAX, PageId, Pin, PinId};

use crate::calls::maps::live_map;
use crate::ctx::Ctx;
use crate::state::{State, fresh};

/// A pin as the writer placed it. Positions are checked by the save, not by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PinDraft {
    /// The map the pin sits on.
    pub map: PageId,
    /// The page the pin points at.
    pub page: PageId,
    /// Horizontal position, in 1/10 000 of the picture's width.
    pub x: u32,
    /// Vertical position, in 1/10 000 of the picture's height.
    pub y: u32,
    /// Short text shown next to the pin; empty when none.
    pub label: String,
}

/// Adds a pin, or changes the pin `id` when `base` is the draft the writer started from.
/// A save clears `conflict` and `of`. Answers the saved pin's id.
pub(crate) fn save(
    cx: &mut Ctx<'_>,
    draft: PinDraft,
    id: Option<PinId>,
    base: Option<&PinDraft>,
) -> Result<PinId, ApiError> {
    let kept = match id {
        Some(id) => Some(cx.state.pins.get(id).ok_or(ApiError::NotFound)?.clone()),
        None => None,
    };
    let (x, y) = position(&draft)?;
    if draft.label.chars().count() > LABEL_MAX {
        return Err(ApiError::Pin(PinRefusal::LabelTooLong));
    }
    let moved_in = kept.as_ref().is_none_or(|held| held.map != draft.map);
    if moved_in {
        check_map(cx.state, draft.map)?;
    }
    if kept.as_ref().is_none_or(|held| held.page != draft.page) {
        check_page(cx.state, draft.page)?;
    }
    if kept
        .as_ref()
        .is_some_and(|held| base != Some(&draft_of(held)))
    {
        return Err(ApiError::Conflict);
    }
    if moved_in && cx.state.pins.on_map(draft.map) >= PINS_PER_MAP_MAX {
        return Err(ApiError::Pin(PinRefusal::MapFull));
    }
    let pin = Pin {
        id: match id {
            Some(id) => id,
            None => fresh()?,
        },
        map: draft.map,
        page: draft.page,
        x,
        y,
        label: draft.label,
        conflict: false,
        of: None,
        created: kept.as_ref().map_or(cx.now, |held| held.created),
        updated: cx.now,
        extra: kept.map_or_else(Extra::new, |held| held.extra),
    };
    let saved = pin.id;
    cx.put_pin(pin)?;
    Ok(saved)
}

/// The draft a pin is saved from: what the writer sees of it.
pub(crate) fn draft_of(pin: &Pin) -> PinDraft {
    PinDraft {
        map: pin.map,
        page: pin.page,
        x: u32::from(pin.x),
        y: u32::from(pin.y),
        label: pin.label.clone(),
    }
}

/// Removes the pin `id` for good, leaving its marker, if it still is what `base` says.
pub(crate) fn remove(cx: &mut Ctx<'_>, id: PinId, base: &PinDraft) -> Result<(), ApiError> {
    let held = cx.state.pins.get(id).ok_or(ApiError::NotFound)?;
    if draft_of(held) != *base {
        return Err(ApiError::Conflict);
    }
    cx.remove_pin(id)
}

/// Whether the pin is shown: its map is a live map and its page is not in the trash. A pin
/// whose page is not here, or was purged, is shown with that said.
pub(crate) fn shown(state: &State, pin: &Pin) -> bool {
    live_map(state, pin.map).is_some() && page_gone(state, pin.page) != Some(PageGone::Trashed)
}

/// Why `page` cannot be opened; `None` when it can.
pub(crate) fn page_gone(state: &State, page: PageId) -> Option<PageGone> {
    match state.pages.get(&page) {
        Some(found) if found.meta.trashed.is_some() => Some(PageGone::Trashed),
        Some(_) => None,
        None if state.tombstones.contains_key(&page) => Some(PageGone::Purged),
        None => Some(PageGone::NotHere),
    }
}

/// Both coordinates as `u16`, once each is at most [`POSITION_MAX`].
fn position(draft: &PinDraft) -> Result<(u16, u16), ApiError> {
    let refused = || ApiError::Pin(PinRefusal::OutsideImage);
    let x = u16::try_from(draft.x).ok().ok_or_else(refused)?;
    let y = u16::try_from(draft.y).ok().ok_or_else(refused)?;
    if x > POSITION_MAX || y > POSITION_MAX {
        return Err(refused());
    }
    Ok((x, y))
}

/// A map is a live page of kind `map`, with or without a picture; any other page is refused.
fn check_map(state: &State, map: PageId) -> Result<(), ApiError> {
    live_map(state, map)
        .map(|_page| ())
        .ok_or(ApiError::NotFound)
}

/// The page of a pin must be here and not in the trash; the reason says which it is not.
fn check_page(state: &State, page: PageId) -> Result<(), ApiError> {
    page_gone(state, page).map_or(Ok(()), |gone| {
        Err(ApiError::Pin(PinRefusal::PageUnavailable(gone)))
    })
}
