//! Ordinary revisions that an independent review found shown wrongly.

use super::{A, B, C, lines, plain};
use crate::compare::{Change, bring_back, can_come_back};

#[test]
fn a_paragraph_cut_in_three_is_one_passage_and_comes_back_whole() {
    let (whole, parts) = (format!("{A} {B} {C}"), format!("{A}\n\n{B}\n\n{C}"));
    let cut = plain(&whole, &parts);
    assert_eq!(cut.passages.len(), 1, "{cut:?}");
    assert_eq!(bring_back(&whole, &parts, &cut, 0), Some(whole.clone()));
    let joined = plain(&parts, &whole);
    assert_eq!(joined.passages.len(), 1, "{joined:?}");
    assert_eq!(bring_back(&parts, &whole, &joined, 0), Some(parts));
}

#[test]
fn a_short_line_of_common_words_is_not_found_in_a_long_new_paragraph() {
    let end = "The bell rang and rang.";
    let long = "By the time the last of the crates had been carried up from the boat it was dark, \
        and she could see nothing of the harbour but the lamps. Her brother was still down there \
        with the men, arguing over what was owed to them, and it was clear that all of it would \
        go wrong again. There was a smell of tar. She went in to the fire.";
    for line in [
        "And that was all there was to it.",
        "She was still there with him.",
    ] {
        let found = plain(&format!("{line}\n\n{end}"), &format!("{long}\n\n{end}"));
        let changes: Vec<Change> = found.passages.iter().map(|it| it.change).collect();
        assert_eq!(
            changes,
            [Change::Removed, Change::Added, Change::Same],
            "{line}"
        );
    }
}

#[test]
fn what_went_keeps_the_space_it_had() {
    assert_eq!(
        lines("She waited there quietly.", "She waited there."),
        ["~: She waited there [-quietly-]."]
    );
    assert_eq!(
        lines(
            "He took the rope, the lamp and the knife.",
            "He took the rope and the knife."
        ),
        ["~: He took the rope[-, the lamp -]and the knife."]
    );
}

#[test]
fn a_name_made_a_link_beside_an_apostrophe_did_not_change() {
    for (old, new) in [
        (
            "Iris's eyes were grey. She saw d'Iris too.",
            "[[Iris]]'s eyes were grey. She saw d'[[Iris]] too.",
        ),
        ("Iris’s eyes were grey.", "[[Iris]]’s eyes were grey."),
    ] {
        assert_eq!(plain(old, new).passages[0].change, Change::Same, "{new}");
    }
}

#[test]
fn a_scene_break_does_not_make_its_neighbours_move() {
    let ferry = "The ferry left at nine with half its lamps out.";
    let mara = "Mara slept until the bell and dreamed of salt.";
    let old = format!("{ferry}\n\n* * *\n\n{mara}");
    let new = format!(
        "Nobody had swept the quay since the storm.\n\n* * *\n\n{}\n\n* * *\n\n{}",
        ferry.replace("nine", "ten"),
        mara.replace("dreamed", "dreamt")
    );
    let changes: Vec<Change> = plain(&old, &new)
        .passages
        .iter()
        .map(|it| it.change)
        .collect();
    let expected = [
        Change::Added,
        Change::Added,
        Change::Reworded,
        Change::Same,
        Change::Reworded,
    ];
    assert_eq!(changes, expected);
}

#[test]
fn a_word_or_two_never_move() {
    let found = lines(
        &format!("— Non.\n\n{A}\n\n{B}"),
        &format!("{A}\n\n{B}\n\n— Non."),
    );
    assert_eq!(
        (found[0].as_str(), found[3].as_str()),
        ("gone: — Non.", "new: — Non.")
    );
}

#[test]
fn marks_that_would_turn_the_text_around_them_stay_away() {
    let old = format!("{A}\n\nB side %%note%% end.\n\n{C}");
    let open = format!("{A}\n\n%%todo look at this again\n\n{C}");
    assert_eq!(
        can_come_back(&old, &open, &plain(&old, &open)),
        [0_usize; 0],
        "open comment"
    );
    let fenced = format!("{A}\n\n```\nlet the lamps be lit\n```\n\n{C}");
    let without = format!("{A}\n\n{C}");
    assert_eq!(
        can_come_back(&fenced, &without, &plain(&fenced, &without)),
        [2],
        "no lone fence"
    );
}

#[test]
fn four_dots_are_the_same_however_they_are_typed() {
    assert_eq!(
        plain("And then....", "And then….").passages[0].change,
        Change::Same
    );
}

#[test]
fn an_accent_typed_apart_is_the_same_letter() {
    let found = plain("Un e\u{301}te\u{301} long.", "Un été long.");
    assert_eq!(found.passages[0].change, Change::Same);
}
