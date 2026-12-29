//! What the writer sees of a page found by its text.

use super::{doc, marked};
use crate::Index;

/// The snippet of a page with this body, with marked words in square brackets.
fn seen(query: &str, body: &str) -> String {
    let mut index = Index::new();
    index.upsert(doc(1, "Zanzibar", &[], "note", body));
    let hit = index.text(query, &[], 1).remove(0);
    marked(&hit.snippet, &hit.ranges)
}

#[test]
fn marks_are_on_the_whole_words_that_match() {
    let cases = [
        ("needle", "a [needle] here"),
        ("need", "a [needle] here, [Needles] there"),
        ("red need", "[red] redder [needle] here"),
        ("elodie", "so [Élodie] said, and [ELODIE] sang"),
        ("zanzibar", "only the title has it"),
    ];
    for (query, expected) in cases {
        let body = expected.replace(['[', ']'], "");
        assert_eq!(seen(query, &body), expected, "query {query:?}");
    }
}

#[test]
fn space_around_the_text_is_neither_shown_nor_called_left_out() {
    assert_eq!(seen("needle", " \n\n é needle here \n "), "é [needle] here");
}

#[test]
fn a_snippet_holds_forty_characters_before_the_word_and_120_in_all() {
    let (lead, tail) = ("é".repeat(39), "ü".repeat(73));
    let full = format!("{lead} needle {tail}");
    assert_eq!(full.chars().count(), 120);
    assert_eq!(seen("needle", &full), format!("{lead} [needle] {tail}"));
    assert_eq!(
        seen("needle", &format!("old {full} more")),
        format!("…{lead} [needle] {tail}…"),
        "both neighbours fit exactly"
    );
    assert_eq!(
        seen("needle", &format!("old {full}ü more")),
        format!("…{lead} [needle]…"),
        "the word after is one character too long"
    );
    assert_eq!(
        seen("needle", &format!("old é{full} more")),
        format!("…[needle] {tail}…"),
        "the word before is one character too long"
    );
}

#[test]
fn a_word_in_an_unbroken_run_is_still_shown_whole() {
    let (before, after) = ("a".repeat(60), "b".repeat(200));
    let long = "needle".repeat(30);
    let cases = [
        (format!("{before}-needle-{after}"), "…[needle]…".to_owned()),
        (format!("{before}-needle"), "…[needle]".to_owned()),
        (format!("needle-{after}"), "[needle]…".to_owned()),
        (format!("so {long} it"), format!("so [{long}]…")),
    ];
    for (body, expected) in cases {
        assert_eq!(seen("needle", &body), expected);
    }
}

#[test]
fn a_far_second_match_is_left_out_with_its_mark() {
    let gap = "word ".repeat(30);
    let shown = seen("needle", &format!("needle needle {gap}needle"));
    assert!(shown.starts_with("[needle] [needle] word "), "{shown}");
    assert!(shown.ends_with(" word…"), "{shown}");
    assert_eq!(shown.matches('[').count(), 2, "{shown}");
}

#[test]
fn a_page_found_by_title_whose_text_never_breaks_has_no_marks() {
    assert!(!seen("zanzibar", &"a".repeat(200)).contains('['));
}
