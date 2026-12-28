//! What an author sees for the usual kinds of revision.

mod props;
mod restore;
mod review;
mod speed;

use super::{Change, Comparison, Passage, PassageKind, Side, Style, compare};
use crate::links::{Link, LinkTarget};

fn words_of(link: &Link) -> String {
    match (&link.label, &link.target) {
        (Some(label), _) => label.clone(),
        (None, LinkTarget::Title(title)) => title.clone(),
        (None, LinkTarget::Page(_)) => "someone".to_owned(),
    }
}

fn plain(old: &str, new: &str) -> Comparison {
    compare(old, new, &words_of)
}

/// A passage in one line: what happened, then `[-gone-]` and `{+came+}` inside the words.
fn line(passage: &Passage) -> String {
    let how = match passage.change {
        Change::Same => "=".to_owned(),
        Change::Reworded => "~".to_owned(),
        Change::Added => "new".to_owned(),
        Change::Removed => "gone".to_owned(),
        Change::MovedHere(from) => format!("from {from}"),
        Change::MovedAway(to) => format!("to {to}"),
    };
    let words: String = passage
        .runs
        .iter()
        .map(|run| match run.side {
            Side::Old if passage.change != Change::Removed => format!("[-{}-]", run.text),
            Side::New if passage.change != Change::Added => format!("{{+{}+}}", run.text),
            Side::Both | Side::Old | Side::New => run.text.clone(),
        })
        .collect();
    format!("{how}: {words}")
}

fn lines(old: &str, new: &str) -> Vec<String> {
    plain(old, new).passages.iter().map(line).collect()
}

const A: &str = "Mara counted the lamps along the quay.";
const B: &str = "The ferry was late, and nobody said why.";
const C: &str = "She bought one ticket and folded it twice.";

#[test]
fn changed_words_are_marked_inside_their_paragraph() {
    let old = format!("{A}\n\n{B}\n\n{C}");
    let new = old.replace("one ticket", "two tickets");
    assert_eq!(
        lines(&old, &new),
        [
            format!("= {A}").replace("= ", "=: "),
            format!("=: {B}"),
            "~: She bought [-one ticket -]{+two tickets +}and folded it twice.".to_owned(),
        ]
    );
}

#[test]
fn a_paragraph_that_grew_a_lot_is_still_the_same_one() {
    let more = "gulls over the wall, lamps and rope and rain. ".repeat(5);
    let found = plain(C, &format!("{C} {more}"));
    assert_eq!(found.passages.len(), 1, "{found:?}");
    assert_eq!(found.passages[0].change, Change::Reworded);
    assert!(
        found.passages[0]
            .runs
            .iter()
            .all(|run| run.side != Side::Old)
    );
}

#[test]
fn a_paragraph_that_only_moved_is_said_to_have_moved() {
    let old = format!("{A}\n\n{B}\n\n{C}\n\nThe end.");
    let new = format!("{B}\n\n{C}\n\n{A}\n\nThe end.");
    assert_eq!(
        lines(&old, &new),
        [
            "to 3: ".to_owned(),
            format!("=: {B}"),
            format!("=: {C}"),
            format!("from 0: {A}"),
            "=: The end.".to_owned(),
        ]
    );
}

#[test]
fn a_moved_paragraph_with_a_new_word_shows_both() {
    let old = format!("{B}\n\n{A}\n\n{C}");
    let new = format!("{A}\n\n{C}\n\n{B}").replace("nobody", "no one");
    let found = lines(&old, &new);
    assert_eq!(found[0], "to 3: ");
    assert_eq!(
        found[3],
        "from 0: The ferry was late, and [-nobody -]{+no one +}said why."
    );
}

#[test]
fn what_came_and_what_went_are_whole_paragraphs() {
    let found = lines(&format!("{A}\n\n{B}"), &format!("{A}\n\nA gull screamed."));
    assert_eq!(
        found[1..],
        [format!("gone: {B}"), "new: A gull screamed.".to_owned()]
    );
    assert_eq!(lines("", A), [format!("new: {A}")]);
    assert_eq!(lines(A, " \n\n"), [format!("gone: {A}")]);
    assert!(lines("", "\n").is_empty(), "nothing on either side");
}

#[test]
fn a_split_and_a_join_stay_one_passage() {
    let (whole, two) = (format!("{A} {B}"), format!("{A}\n\n{B}"));
    let cut = plain(&whole, &two);
    assert_eq!(cut.passages.len(), 1, "{cut:?}");
    let expected =
        "~: Mara counted the lamps along the quay.{+\n+}The ferry was late, and nobody said why.";
    assert_eq!(line(&cut.passages[0]).replace("quay. ", "quay."), expected);
    let back = line(&plain(&two, &whole).passages[0]);
    assert!(back.contains("quay.") && back.contains("[-\n-]"), "{back}");
}

#[test]
fn quote_marks_spaces_and_dots_are_not_changes() {
    let old = "\"Tu viens ?\" dit-elle... C'est l'heure !";
    let new = "«\u{a0}Tu viens\u{202f}?\u{a0}» dit-elle… C’est l’heure\u{202f}!";
    let found = plain(old, new);
    assert_eq!(found.passages[0].change, Change::Same, "{found:?}");
    assert_eq!(found.passages[0].runs[0].text, new, "shown as it is now");
    assert_eq!(found.restyled, 1);
    assert_eq!(plain(old, old).restyled, 0);
}

#[test]
fn french_words_are_compared_whole() {
    let found = lines(
        "L’été, peut-être, elle partira\u{202f}!",
        "L’hiver, peut-être, elle partira\u{202f}?",
    );
    assert_eq!(
        found,
        ["~: [-L’été-]{+L’hiver+}, peut-être, elle partira\u{202f}[-!-]{+?+}"]
    );
}

#[test]
fn a_lone_common_word_between_two_changes_is_not_kept_apart() {
    let found = lines(
        "He went slowly through the narrow gate and home again that same night.",
        "He went running across the harbour wall and home again that same night.",
    );
    assert_eq!(
        found,
        [
            "~: He went [-slowly through the narrow gate -]{+running across the harbour wall +}and home again that same night."
        ]
    );
}

#[test]
fn looks_are_shown_not_typed() {
    let found = plain("She said *no* twice today.", "She said **no** twice today.");
    let runs = &found.passages[0].runs;
    let gone = runs.iter().find(|run| run.side == Side::Old).unwrap();
    let came = runs.iter().find(|run| run.side == Side::New).unwrap();
    assert_eq!(
        (gone.text.trim(), gone.styles.as_slice()),
        ("no", &[Style::Italic][..])
    );
    assert_eq!(
        (came.text.trim(), came.styles.as_slice()),
        ("no", &[Style::Bold][..])
    );
}

#[test]
fn a_heading_made_of_a_paragraph_says_what_it_was() {
    let found = plain("The quay at night", "## The quay at night");
    let passage = &found.passages[0];
    assert_eq!(passage.kind, PassageKind::Heading(2));
    assert_eq!(passage.kind_was, Some(PassageKind::Text));
    assert_eq!(line(passage), "~: The quay at night");
}

#[test]
fn links_compare_by_the_words_they_show() {
    let id = "0123456789abcdefghjkmnpqrs";
    let old = "Then Iris met the old captain.";
    let linked = format!("Then [[Iris]] met [[@{id}|the old captain]].");
    assert_eq!(lines(old, &linked), ["=: Then Iris met the old captain."]);
    let renamed = format!("Then [[Iris]] met [[@{id}|the _young_ captain]].");
    assert_eq!(
        lines(&linked, &renamed)[0],
        "~: Then Iris met the [-old -]{+_young_ +}captain."
    );
}

#[test]
fn a_comment_over_several_lines_is_one_passage_and_an_open_one_is_text() {
    let found = plain(
        "One.\n%%look\n\nagain%% later\nTwo.",
        "One.\n%%look\n\nagain%% later\nTwo.",
    );
    assert_eq!(found.passages.len(), 3);
    assert_eq!(found.passages[1].runs[0].styles, [Style::Note]);
    assert_eq!(found.passages[1].runs[0].text.trim_end(), "look\n\nagain");
    assert_eq!(
        lines("One.\n%%open\nTwo.", "One.\n%%open\nTwo.")[1],
        "=: %%open"
    );
}

#[test]
fn blocks_have_their_kind_and_breaks_never_move() {
    let text = "# Night\n> quoted\n- salt\n12) rope\n* * *\nWords.";
    let kinds: Vec<PassageKind> = plain(text, text)
        .passages
        .iter()
        .map(|it| it.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            PassageKind::Heading(1),
            PassageKind::Quote,
            PassageKind::Item,
            PassageKind::Text,
            PassageKind::Break,
            PassageKind::Text,
        ]
    );
    let moved = lines(&format!("* * *\n{A}\n{B}"), &format!("{A}\n{B}\n* * *"));
    assert_eq!(moved.first().map(String::as_str), Some("gone: "));
    assert_eq!(moved.last().map(String::as_str), Some("new: "));
}
