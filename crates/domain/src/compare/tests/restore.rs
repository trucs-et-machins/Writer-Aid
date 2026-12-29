use super::{A, B, C, plain};
use crate::compare::{Change, bring_back};

fn back(old: &str, new: &str, which: fn(&Change) -> bool) -> Option<String> {
    let found = plain(old, new);
    let index = found.passages.iter().position(|it| which(&it.change))?;
    bring_back(old, new, &found, index)
}

const fn gone(change: &Change) -> bool {
    matches!(change, Change::Removed)
}

const fn reworded(change: &Change) -> bool {
    matches!(change, Change::Reworded)
}

#[test]
fn a_removed_paragraph_goes_in_where_it_stood() {
    let old = format!("{A}\n\n{B}\n\n{C}\n");
    for part in [A, B, C] {
        let new = old.replace(&format!("{part}\n\n"), "");
        let new = new.replace(
            &format!("\n\n{C}\n"),
            if part == C { "\n" } else { "\n\n!\n" },
        );
        let new = new.replace('!', C);
        let result = back(&old, &new, gone).unwrap();
        assert_eq!(result.trim_end(), old.trim_end(), "without {part}");
    }
}

#[test]
fn single_line_breaks_and_indents_are_kept() {
    let old = format!("{A}\n\u{2003}{B}\n{C}");
    assert_eq!(back(&old, &format!("{A}\n{C}"), gone), Some(old));
}

#[test]
fn into_an_empty_page() {
    assert_eq!(back(A, " \n", gone).as_deref(), Some(A));
}

#[test]
fn a_reworded_paragraph_gets_its_old_words_and_marks() {
    let old = format!("{A}\n\n## The *old* [[Iris|captain]] sleeps tonight\n\n{C}");
    let new = old.replace("## The *old*", "The young");
    assert_eq!(back(&old, &new, reworded), Some(old));
}

#[test]
fn a_split_paragraph_becomes_one_again() {
    let old = format!("{A} {B}\n\n{C}");
    let new = format!("{A}\n\n{B}\n\n{C}");
    assert_eq!(back(&old, &new, reworded), Some(old));
}

#[test]
fn an_open_comment_is_never_brought_back() {
    let old = format!("{A}\n\n%%{B}\n\n{C}");
    assert_eq!(back(&old, &format!("{A}\n\n{C}"), gone), None);
    let open = format!("{A}\n\n{B} %%\n\n{C}");
    let closed = format!("{A}\n\n{B}\n\n{C}");
    assert_eq!(back(&closed, &open, reworded), None);
}

#[test]
fn nothing_to_bring_back() {
    let new = format!("{A}\n\n{B}");
    let found = plain(A, &new);
    assert_eq!(bring_back(A, &new, &found, 0), None, "the same");
    assert_eq!(bring_back(A, &new, &found, 2), None, "not there");
}

const fn came(change: &Change) -> bool {
    matches!(change, Change::Added)
}

#[test]
fn an_added_paragraph_is_taken_out_with_its_lines() {
    let two = format!("{A}\n\n{B}");
    let new = format!("{A}\n\n  {C}  \n\n{B}");
    assert_eq!(
        back(&two, &new, came),
        Some(two.clone()),
        "indent and trail go"
    );
    let led = format!("\n{C}\n\n{A}");
    assert_eq!(
        back(A, &led, came),
        Some(format!("\n{A}")),
        "lines above stay"
    );
    let ended = format!("{A}\n\n{C}\n");
    assert_eq!(
        back(A, &ended, came),
        Some(format!("{A}\n")),
        "ends as before"
    );
}

#[test]
fn taking_out_never_underlines_the_line_above_into_a_heading() {
    let old = format!("{A}\n\n---");
    let new = format!("{A}\n{C}\n---");
    assert_eq!(back(&old, &new, came), Some(old));
}
