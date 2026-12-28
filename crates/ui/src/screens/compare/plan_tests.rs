use wa_domain::{Passage, Span, compare};

use super::{Place, Row, jump, rows, stops};

/// `n` paragraphs, those at `changed` written anew in the newer text.
fn passages(n: usize, changed: &[usize]) -> Vec<Passage> {
    let text = |mark: &str| -> String {
        let line = |at: usize| {
            let word = if changed.contains(&at) { mark } else { "same" };
            format!("Paragraph {at} says {word} things about the quay.\n\n")
        };
        (0..n).map(line).collect()
    };
    compare(&text("old"), &text("new"), &|_link| String::new()).passages
}

#[test]
fn a_long_unchanged_stretch_folds_but_for_its_edges() {
    let found = rows(&passages(12, &[5]), &[]);
    let one = Row::Passage;
    assert_eq!(
        found,
        [Row::Fold(0, 4), one(4), one(5), one(6), Row::Fold(7, 12)]
    );
}

#[test]
fn a_short_stretch_stays() {
    let all: Vec<Row> = (0..5).map(Row::Passage).collect();
    assert_eq!(rows(&passages(5, &[0, 4]), &[]), all, "one would fold");
    assert_eq!(rows(&passages(2, &[1]), &[]).len(), 2);
    assert!(rows(&[], &[]).is_empty(), "nothing");
}

#[test]
fn every_passage_is_in_exactly_one_row() {
    for changed in [&[][..], &[0], &[9], &[0, 9], &[3, 4], &[2, 7]] {
        let mut next = 0;
        for row in rows(&passages(10, changed), &[]) {
            next = match row {
                Row::Passage(at) if at == next => at + 1,
                Row::Fold(from, to) if from == next && to > from => to,
                Row::Passage(_) | Row::Fold(..) => panic!("{row:?} after {next}"),
            };
        }
        assert_eq!(next, 10, "{changed:?}");
    }
}

#[test]
fn a_passage_just_brought_back_is_not_folded_away() {
    let all = passages(12, &[]);
    let was: Vec<Span> = all.get(6).and_then(|it| it.was).into_iter().collect();
    let found = rows(&all, &was);
    assert!(found.contains(&Row::Passage(6)), "{found:?}");
    assert!(stops(&all).is_empty(), "but it is no change");
}

#[test]
fn a_move_is_one_stop() {
    let old = "The first one stays here.\n\nThe second one goes down.\n\nThe third one stays too.\n\nThe last.";
    let new = "The first one stays here.\n\nThe third one stays too.\n\nThe last.\n\nThe second one goes down.";
    let found = compare(old, new, &|_link| String::new());
    assert_eq!(stops(&found.passages), [4]);
}

#[test]
fn jumps_follow_the_reader() {
    use Place::{Above, Below};
    let stops = [2, 5, 9];
    let from = |places: [Place; 3], forward| jump(&stops, &places, None, forward);
    assert_eq!(from([Below; 3], true), Some(2), "the first below");
    assert_eq!(from([Above, Above, Below], true), Some(9), "scrolled on");
    assert_eq!(from([Above, Below, Below], false), Some(2), "scrolled up");
    assert_eq!(from([Above; 3], true), Some(9), "past all");
    assert_eq!(from([Below; 3], false), Some(2), "before all");
    assert_eq!(jump(&[], &[], None, true), None, "no change");
}

#[test]
fn jumps_go_on_from_a_passage_that_is_no_change_any_more() {
    let (stops, places) = ([2, 5, 9], [Place::Seen; 3]);
    let go = |at, forward| jump(&stops, &places, Some(at), forward);
    assert_eq!(go(5, true), Some(9), "from a change");
    assert_eq!(
        (go(4, true), go(4, false)),
        (Some(5), Some(2)),
        "brought back"
    );
    assert_eq!((go(9, true), go(2, false)), (Some(9), Some(2)), "the ends");
}
