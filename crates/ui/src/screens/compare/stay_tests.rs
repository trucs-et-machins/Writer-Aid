use wa_domain::{Change, Passage, PassageKind, Span};

use super::Stay;

fn span(start: usize) -> Span {
    Span {
        start,
        end: start + 5,
    }
}

fn part(change: Change, was: Option<Span>) -> Passage {
    Passage {
        kind: PassageKind::Text,
        kind_was: None,
        change,
        runs: Vec::new(),
        was,
        now: None,
    }
}

#[test]
fn an_added_passage_stays_with_the_one_before_it() {
    let passages = [part(Change::Same, Some(span(0))), part(Change::Added, None)];
    assert_eq!(Stay::of(&passages, 1), Some(Stay::Out(Some(span(0)))));
}

#[test]
fn an_added_passage_skips_added_ones_and_moved_away_ones() {
    let passages = [
        part(Change::Same, Some(span(0))),
        part(Change::MovedAway(4), Some(span(10))),
        part(Change::Added, None),
        part(Change::Added, None),
    ];
    assert_eq!(Stay::of(&passages, 3), Some(Stay::Out(Some(span(0)))));
    let moved_here = [
        part(Change::MovedHere(0), Some(span(20))),
        part(Change::Added, None),
    ];
    assert_eq!(Stay::of(&moved_here, 1), Some(Stay::Out(Some(span(20)))));
}

#[test]
fn an_added_passage_with_nothing_before_it_stays_nowhere() {
    let first = [part(Change::Added, None)];
    assert_eq!(Stay::of(&first, 0), Some(Stay::Out(None)));
    let only_added = [part(Change::Added, None), part(Change::Added, None)];
    assert_eq!(Stay::of(&only_added, 1), Some(Stay::Out(None)));
}

#[test]
fn a_passage_with_a_place_stays_on_it() {
    let passages = [
        part(Change::Removed, Some(span(3))),
        part(Change::Reworded, Some(span(9))),
    ];
    assert_eq!(Stay::of(&passages, 0), Some(Stay::Back(span(3))));
    assert_eq!(Stay::of(&passages, 1), Some(Stay::Back(span(9))));
}

#[test]
fn a_passage_without_a_place_and_not_added_has_no_stay() {
    let passages = [part(Change::Reworded, None)];
    assert_eq!(Stay::of(&passages, 0), None);
    assert_eq!(Stay::of(&passages, 5), None, "no such passage");
}

#[test]
fn what_is_shown_is_the_place() {
    assert_eq!(Stay::Back(span(1)).spot(), Some(span(1)));
    assert_eq!(Stay::Out(Some(span(2))).spot(), Some(span(2)));
    assert_eq!(Stay::Out(None).spot(), None);
}
