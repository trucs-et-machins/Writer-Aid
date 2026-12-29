use wa_api::{SnapshotCompared, SnapshotInfo};
use wa_domain::{Change, SnapshotId, Timestamp, compare, count_words};

use super::{also, back, back_icon, folded, label, moved_away, position, summary, toast};

fn compared(old: &str, new: &str) -> SnapshotCompared {
    SnapshotCompared {
        title: "The Ferry".to_owned(),
        trashed: false,
        earlier: SnapshotInfo {
            id: SnapshotId::from_bytes([1; 16]),
            label: "Draft 1".to_owned(),
            taken: Timestamp::from_millis(0),
            words: count_words(old),
        },
        later: None,
        words: count_words(new),
        title_was: None,
        details_differ: false,
        text: compare(old, new, &|_link| String::new()),
        back: Vec::new(),
        seen: String::new(),
    }
}

const A: &str = "Mara counted the lamps along the quay.";
const B: &str = "The ferry was late, and nobody said why.";
const C: &str = "She bought one ticket and folded it.";

#[test]
fn the_summary_counts_paragraphs_and_words() {
    let old = [A, B, C].join("\n\n");
    let same = summary(&compared(&old, &old));
    assert_eq!(same, "The text is the same.");
    let one = summary(&compared(&old, &old.replace("one ticket", "two tickets")));
    assert_eq!(one, "1 paragraph changed · as long as before");
    let new = [&A.replace("the lamps", "lamps"), C, "A gull.", "It rained."].join("\n\n");
    let more = summary(&compared(&old, &new));
    assert_eq!(
        more,
        "1 paragraph changed, 2 added, 1 removed · 5 words shorter"
    );
    let moved = summary(&compared(&old, &[B, C, A].join("\n\n")));
    assert_eq!(moved, "1 paragraph moved · as long as before");
    let broken = summary(&compared(&old, &[A, "* * *", B, C].join("\n\n")));
    assert_eq!(broken, "1 scene break changed · as long as before");
}

#[test]
fn what_is_not_marked_is_said() {
    let mut found = compared("It's late...", "It’s late…");
    assert_eq!(summary(&found), "The text is the same.");
    found.title_was = Some("Quay".to_owned());
    found.details_differ = true;
    let lines = also(&found);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert_eq!(lines[0], "Its title was “Quay”.");
    assert!(
        lines[2].starts_with("In 1 paragraph only the style"),
        "{lines:?}"
    );
}

#[test]
fn a_moved_passage_is_named_at_both_places() {
    let found = compared(&[A, B, C].join("\n\n"), &[B, C, A].join("\n\n"));
    let passages = &found.text.passages;
    let away = moved_away(0, 3, passages.get(3));
    assert_eq!(
        away,
        "“Mara counted the lamps along the quay.” moved further down"
    );
    let here = label(3, &passages[3]);
    assert_eq!(here.as_deref(), Some("Moved here from further up"));
    assert_eq!(label(0, &passages[0]), None, "it has its own line");
}

#[test]
fn a_changed_kind_is_said() {
    let found = compared("The quay at night", "## The quay at night");
    let line = label(0, &found.text.passages[0]);
    assert_eq!(line.as_deref(), Some("Now a heading, was plain text"));
}

#[test]
fn small_words() {
    assert_eq!(position(None, 0), "No changes");
    assert_eq!(position(None, 1), "1 change");
    assert_eq!(position(Some(1), 7), "Change 2 of 7");
    assert_eq!(folded(12), "12 paragraphs unchanged");
}

#[test]
fn a_removed_passage_is_brought_back() {
    let gone = compared(A, "");
    let passage = &gone.text.passages[0];
    assert_eq!(passage.change, Change::Removed);
    assert_eq!(back(passage), "Bring back");
    assert_eq!(back_icon(passage), "undo");
    assert_eq!(toast(Change::Removed), "Brought back into the page.");
}

#[test]
fn an_added_passage_is_taken_out() {
    let found = compared(A, &[A, B].join("\n\n"));
    let passage = &found.text.passages[1];
    assert_eq!(passage.change, Change::Added);
    assert_eq!(back(passage), "Take this out");
    assert_eq!(back_icon(passage), "delete");
    assert_eq!(toast(Change::Added), "Taken out of the page.");
}

#[test]
fn a_changed_passage_gets_the_old_wording_back() {
    let found = compared(A, &A.replace("the lamps", "lamps"));
    let passage = &found.text.passages[0];
    assert_eq!(passage.change, Change::Reworded);
    assert_eq!(back(passage), "Bring back the old wording");
    assert_eq!(back_icon(passage), "undo");
    assert_eq!(toast(Change::Reworded), "Brought back into the page.");
}
