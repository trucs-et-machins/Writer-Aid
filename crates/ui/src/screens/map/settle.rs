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

/// The steps a choice makes. `other` is the other pin and its draft, when it is here.
pub fn plan(keep: Keep, copy: (PinId, PinDraft), other: Option<(PinId, PinDraft)>) -> Vec<Step> {
    let (copy_id, copy_draft) = copy;
    match (keep, other) {
        (Keep::This, Some((other_id, other_draft))) => vec![
            Step::Save {
                id: copy_id,
                draft: copy_draft,
            },
            Step::Remove {
                id: other_id,
                base: other_draft,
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
mod tests {
    use wa_api::{PinDraft, PinView};
    use wa_domain::{Id, PageId, PinId};

    use super::{Keep, Step, choices, copy_waiting, partner, plan};

    fn pin(byte: u8, conflict: bool, of: Option<u8>) -> PinView {
        PinView {
            id: Id::from_bytes([byte; 16]),
            x: 1,
            y: 2,
            label: String::new(),
            page: PageId::from_bytes([9; 16]),
            page_title: "Maren".to_owned(),
            gone: None,
            conflict,
            of: of.map(|b| Id::from_bytes([b; 16])),
        }
    }

    fn draft(byte: u8) -> PinDraft {
        PinDraft {
            map: PageId::from_bytes([1; 16]),
            page: PageId::from_bytes([9; 16]),
            x: u32::from(byte),
            y: 0,
            label: String::new(),
        }
    }

    fn id(byte: u8) -> PinId {
        Id::from_bytes([byte; 16])
    }

    #[test]
    fn with_the_other_pin_all_three_answers_are_offered() {
        let copy = pin(2, true, Some(1));
        let other = pin(1, false, None);
        assert_eq!(
            choices(&copy, Some(&other)),
            [Keep::This, Keep::Other, Keep::Both]
        );
    }

    #[test]
    fn without_the_other_pin_only_keeping_this_one_makes_sense() {
        assert_eq!(choices(&pin(2, true, Some(1)), None), [Keep::This]);
        assert_eq!(choices(&pin(2, true, None), None), [Keep::This]);
    }

    #[test]
    fn keeping_this_one_saves_the_copy_and_removes_the_other() {
        let steps = plan(Keep::This, (id(2), draft(20)), Some((id(1), draft(10))));
        assert_eq!(
            steps,
            [
                Step::Save {
                    id: id(2),
                    draft: draft(20)
                },
                Step::Remove {
                    id: id(1),
                    base: draft(10)
                },
            ]
        );
    }

    #[test]
    fn keeping_the_other_removes_only_the_copy() {
        let steps = plan(Keep::Other, (id(2), draft(20)), Some((id(1), draft(10))));
        assert_eq!(
            steps,
            [Step::Remove {
                id: id(2),
                base: draft(20)
            }]
        );
    }

    #[test]
    fn keeping_both_only_saves_the_copy() {
        let steps = plan(Keep::Both, (id(2), draft(20)), Some((id(1), draft(10))));
        assert_eq!(
            steps,
            [Step::Save {
                id: id(2),
                draft: draft(20)
            }]
        );
    }

    #[test]
    fn the_pair_is_the_copy_and_its_original_both_ways() {
        let pins = [pin(1, false, None), pin(2, true, Some(1))];
        assert_eq!(partner(&pins, id(2)), Some(id(1)));
        assert_eq!(partner(&pins, id(1)), Some(id(2)));
        assert_eq!(copy_waiting(&pins, id(1)), Some(id(2)));
    }

    #[test]
    fn a_copy_whose_original_is_gone_has_no_partner() {
        let pins = [pin(2, true, Some(1))];
        assert_eq!(partner(&pins, id(2)), None);
    }
}
