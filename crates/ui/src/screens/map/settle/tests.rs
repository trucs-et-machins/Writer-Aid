//! Tests of the conflict choices: which answers are offered, and the steps each one takes.

use super::{Keep, Step, choices, copy_waiting, partner, plan, removed_draft};

use wa_api::{PinDraft, PinView};
use wa_domain::{Id, PageId, PinId};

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
fn keeping_this_one_removes_the_other_first_then_saves_the_copy() {
    let steps = plan(Keep::This, (id(2), draft(20)), Some((id(1), draft(10))));
    assert_eq!(
        steps,
        [
            Step::Remove {
                id: id(1),
                base: draft(10)
            },
            Step::Save {
                id: id(2),
                draft: draft(20)
            },
        ],
        "a drop between the two leaves the copy flagged, so a press again finishes"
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
fn undo_brings_back_the_pin_a_choice_removed() {
    let copy = pin(2, true, Some(1));
    let other = pin(1, false, None);
    let map = PageId::from_bytes([1; 16]);
    let back = |keep| removed_draft(keep, map, &copy, Some(&other));
    assert_eq!(back(Keep::Both), None);
    let kept_other = back(Keep::This).expect("the other pin");
    assert_eq!(
        (kept_other.x, kept_other.y),
        (1, 2),
        "the other pin's point"
    );
    let removed_copy = back(Keep::Other).expect("the copy");
    assert_eq!((removed_copy.x, removed_copy.y), (1, 2), "the copy's point");
}

#[test]
fn a_copy_whose_original_is_gone_has_no_partner() {
    let pins = [pin(2, true, Some(1))];
    assert_eq!(partner(&pins, id(2)), None);
}
