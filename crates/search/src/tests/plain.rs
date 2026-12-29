//! Snippets read as the book does: markup, comments and links are not shown.

use super::{doc, marked, pid};
use crate::Index;

/// The snippet for `query` in a page with this body, with hits in square brackets.
fn seen(query: &str, body: &str) -> String {
    let mut index = Index::new();
    index.upsert(doc(1, "Zanzibar", &[], "note", body));
    let hit = index.text(query, &[], 1).remove(0);
    marked(&hit.snippet, &hit.ranges)
}

fn check(query: &str, body: &str, expected: &str) {
    assert_eq!(seen(query, body), expected, "body {body:?}");
}

#[test]
fn an_escaped_asterisk_stays() {
    let none = |_| None;
    let line = crate::readable_tk(r"\*TK\* here", &none);
    assert_eq!(line, r"\*TK\* here", "as typed");
}

#[test]
fn a_title_only_match_never_shows_a_comment() {
    let mut index = Index::new();
    index.upsert(crate::SearchDoc {
        id: wa_domain::PageId::from_bytes([1; 16]),
        title: "Iris".to_owned(),
        aliases: Vec::new(),
        kind: wa_domain::KindKey::new("note").unwrap(),
        body: "A quiet day. %%private thought%%".to_owned(),
    });
    let hit = index.text("iris", &[], 5).remove(0);
    assert_eq!(hit.snippet, "A quiet day.", "the comment stays out");
}

#[test]
fn a_tk_line_reads_without_marks() {
    let none = |_| None;
    let line = crate::readable_tk("## The **lamp** TK", &none);
    assert_eq!(line, "The lamp TK", "heading and emphasis");
    let stray = crate::readable_tk("end of note %% then TK", &none);
    assert_eq!(stray, "end of note then TK", "the TK stays");
}

#[test]
fn headings_and_quotes_lose_their_marks() {
    check(
        "needle",
        "## Dawn\nThe needle rose.",
        "Dawn The [needle] rose.",
    );
    check("needle", "> said the needle", "said the [needle]");
    check("needle", "#### Deep needle", "Deep [needle]");
}

#[test]
fn scene_breaks_are_not_shown() {
    check(
        "needle",
        "Morning.\n\n* * *\n\nNight needle.",
        "Morning. Night [needle].",
    );
    check(
        "needle",
        "Morning.\n---\nNight needle.",
        "Morning. Night [needle].",
    );
}

#[test]
fn emphasis_markers_go_and_the_words_stay() {
    check(
        "needle",
        "**bold** and *it* and _under_ and ~~gone~~ needle.",
        "bold and it and under and gone [needle].",
    );
}

#[test]
fn comments_are_not_shown() {
    check(
        "needle",
        "A %%note to self%% needle here.",
        "A [needle] here.",
    );
    check(
        "needle",
        "%%first%% start %%second%% needle",
        "start [needle]",
    );
}

#[test]
fn a_query_matching_only_a_comment_shows_its_words() {
    check(
        "needle",
        "Text here. %%needle in a note%%",
        "Text here. [needle] in a note",
    );
    check("needle", "Start %%needle open", "Start [needle] open");
}

#[test]
fn links_show_their_label_or_title() {
    check(
        "needle",
        "See [[Mira Vos]] and [[Mira|the pilot]] needle.",
        "See Mira Vos and the pilot [needle].",
    );
}

#[test]
fn a_link_by_id_shows_the_title_of_the_page() {
    let mut index = Index::new();
    index.upsert(doc(2, "Mira Vos", &[], "character", ""));
    index.upsert(doc(
        1,
        "Zanzibar",
        &[],
        "note",
        &format!("[[@{}]] needle", pid(2)),
    ));
    let hit = index.text("needle", &[], 1).remove(0);
    assert_eq!(marked(&hit.snippet, &hit.ranges), "Mira Vos [needle]");
}

#[test]
fn a_link_by_unknown_id_without_label_shows_nothing_of_it() {
    let mut index = Index::new();
    let body = format!("[[@{}]] needle", pid(9));
    index.upsert(doc(1, "Zanzibar", &[], "note", &body));
    let hit = index.text("needle", &[], 1).remove(0);
    assert_eq!(marked(&hit.snippet, &hit.ranges), "[needle]");
    assert!(!hit.snippet.contains("[["));
}

#[test]
fn a_query_only_in_removed_syntax_gives_the_start_of_the_page() {
    let mut index = Index::new();
    let id = pid(9).to_string();
    index.upsert(doc(
        1,
        "Zanzibar",
        &[],
        "note",
        &format!("[[@{id}]] tail words"),
    ));
    let hit = index.text(&id, &[], 1).remove(0);
    assert_eq!(hit.snippet, "tail words");
    assert_eq!(hit.ranges, []);
}

#[test]
fn ordinary_text_is_left_alone() {
    check(
        "needle",
        "snake_case 3 * 4 a > b #hashtag *star needle",
        "snake_case 3 * 4 a > b #hashtag *star [needle]",
    );
    check("needle", "- item needle", "- item [needle]");
    check("needle", "TK needle", "TK [needle]");
}

#[test]
fn size_tags_go_and_the_text_stays() {
    check("needle", "a <big>needle</big> b", "a [needle] b");
}

#[test]
fn newlines_become_single_spaces() {
    check("needle", "one\n\ntwo\nneedle", "one two [needle]");
}
