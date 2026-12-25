//! Choosing between two versions of a pin after a conflict (ADR 0029).
//!
//! A conflict copy has `conflict` and `of`. Saving a pin clears both, so "keep this one" saves
//! the copy as an ordinary pin; removing leaves a marker, so "keep the other" removes the copy
//! and nothing comes back after a sync. "Keep both" only saves the copy. Without the other pin
//! (no `of`, or it is gone), only "keep this one" makes sense.

use wa_api::{PinDraft, PinRemove, PinSave, PinView};
use wa_domain::{PageId, PinId};

use crate::screens::map::edit::view_draft;

mod pair;
pub mod view;

pub use self::pair::pair_view;

/// One of the three answers to a conflict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Keep the copy, and remove the other pin.
    This,
    /// Keep the other pin, and remove the copy.
    Other,
    /// Keep both: the copy becomes an ordinary pin.
    Both,
}

/// One call a choice makes, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Save the pin `id` as it is (clears its conflict flag).
    Save {
        /// The pin.
        id: PinId,
        /// The pin as the writer sees it.
        draft: PinDraft,
    },
    /// Remove the pin `id`, leaving its marker.
    Remove {
        /// The pin.
        id: PinId,
        /// The pin as the writer sees it.
        base: PinDraft,
    },
}

/// The answers that make sense for a copy, given the other pin when it is still here.
pub fn choices(copy: &PinView, other: Option<&PinView>) -> Vec<Keep> {
    match (copy.of, other) {
        (Some(_), Some(_)) => vec![Keep::This, Keep::Other, Keep::Both],
        _ => vec![Keep::This],
    }
}

/// The pin a copy was made from, if it is still in the list.
pub fn other_of<'a>(pins: &'a [PinView], copy: &PinView) -> Option<&'a PinView> {
    let of = copy.of?;
    pins.iter().find(|pin| pin.id == of)
}

/// The steps a choice makes, in order.
///
/// Keeping this one removes the other pin before the copy is saved: a connection that drops
/// between the two leaves the copy flagged, and pressing again finishes. `other` is the other pin
/// and its draft, when it is here.
pub fn plan(keep: Keep, copy: (PinId, PinDraft), other: Option<(PinId, PinDraft)>) -> Vec<Step> {
    let (copy_id, copy_draft) = copy;
    match (keep, other) {
        (Keep::This, Some((other_id, other_draft))) => vec![
            Step::Remove {
                id: other_id,
                base: other_draft,
            },
            Step::Save {
                id: copy_id,
                draft: copy_draft,
            },
        ],
        (Keep::Other, _) => vec![Step::Remove {
            id: copy_id,
            base: copy_draft,
        }],
        (Keep::This | Keep::Both, _) => vec![Step::Save {
            id: copy_id,
            draft: copy_draft,
        }],
    }
}

/// The pin a card's pair highlight should show with `open`: the other pin of a copy, or the
/// copy waiting for an original. Only pins in the list count.
pub fn partner(pins: &[PinView], open: PinId) -> Option<PinId> {
    let current = pins.iter().find(|pin| pin.id == open)?;
    if current.conflict {
        other_of(pins, current).map(|pin| pin.id)
    } else {
        copy_waiting(pins, open)
    }
}

/// The conflict copy waiting for the pin `id`, if one does.
pub fn copy_waiting(pins: &[PinView], id: PinId) -> Option<PinId> {
    pins.iter()
        .find(|pin| pin.conflict && pin.of == Some(id))
        .map(|pin| pin.id)
}

/// The pin a choice removes, as its Undo brings it back: the other pin for "Keep this one", the
/// copy for "Keep the other", none for "Keep both".
pub fn removed_draft(
    keep: Keep,
    map: PageId,
    copy: &PinView,
    other: Option<&PinView>,
) -> Option<PinDraft> {
    match keep {
        Keep::This => other.map(|pin| view_draft(map, pin)),
        Keep::Other => Some(view_draft(map, copy)),
        Keep::Both => None,
    }
}

/// The steps for a copy and its other pin, as the writer sees them on `map`.
pub fn steps_for(keep: Keep, map: PageId, copy: &PinView, other: Option<&PinView>) -> Vec<Step> {
    plan(
        keep,
        (copy.id, view_draft(map, copy)),
        other.map(|pin| (pin.id, view_draft(map, pin))),
    )
}

/// The save call of a step.
pub fn save_call(id: PinId, draft: PinDraft) -> PinSave {
    PinSave {
        id: Some(id),
        base: Some(draft.clone()),
        draft,
        anyway: false,
    }
}

/// The remove call of a step.
pub const fn remove_call(id: PinId, base: PinDraft) -> PinRemove {
    PinRemove { id, base }
}

#[cfg(test)]
mod tests;
