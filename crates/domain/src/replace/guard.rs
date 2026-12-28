//! What a replacement must leave alone, and the check that it did.

use core::ops::Range;

use super::Edit;
use crate::links::{LinkTarget, find_links};
use crate::markers::comment_spans;
use crate::sizes::size_tags;

/// A text after its edits, and where they were.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditedText {
    /// The new text.
    pub text: String,
    /// Each range of the old text that changed, with its new length.
    pub edits: Vec<(Range<usize>, usize)>,
}

/// Whether `with` can stand in any text: one line, without what links and comments are made of.
pub fn usable(with: &str) -> bool {
    !with.contains(['[', ']', '|']) && !with.contains("%%") && !with.contains(char::is_control)
}

/// Where a passage of the old text is after `edits`; one cut by an edit counts it whole.
pub fn moved_to(edits: &[(Range<usize>, usize)], old: &Range<usize>) -> Range<usize> {
    moved(edits, old.start, false)..moved(edits, old.end, true)
}

/// The edits that lead back from the new text to the old one.
pub fn reversed(edits: &[(Range<usize>, usize)]) -> Vec<(Range<usize>, usize)> {
    let (mut added, mut removed) = (0, 0);
    let back = edits.iter().map(|(edit, len)| {
        let start = (edit.start + added).saturating_sub(removed);
        added += len;
        removed += edit.len();
        (start..start + len, edit.len())
    });
    back.collect()
}

fn moved(edits: &[(Range<usize>, usize)], old: usize, is_end: bool) -> usize {
    let (mut added, mut removed) = (0, 0);
    for (edit, len) in edits {
        if edit.end <= old {
            added += len;
            removed += edit.len();
        } else if edit.start < old {
            let inside = if is_end { *len } else { 0 };
            return (edit.start + added + inside).saturating_sub(removed);
        } else {
            break;
        }
    }
    (old + added).saturating_sub(removed)
}

/// `body` if every link, comment and size tag of `old` is still there, and no other one.
pub(super) fn checked(old: &str, body: String, edits: &[Edit]) -> Option<EditedText> {
    let edits: Vec<(Range<usize>, usize)> = edits
        .iter()
        .map(|edit| (edit.at.clone(), edit.text.len()))
        .collect();
    let removed = |at: &Range<usize>| {
        edits
            .iter()
            .any(|(edit, len)| *len == 0 && edit.start <= at.start && at.end <= edit.end)
    };
    let kept = markup(old).into_iter().filter(|at| !removed(at));
    let expected: Vec<Range<usize>> = kept.map(|at| moved_to(&edits, &at)).collect();
    (expected == markup(&body)).then_some(EditedText { text: body, edits })
}

/// Every link, comment and size tag, by kind.
fn markup(text: &str) -> Vec<Range<usize>> {
    let links = find_links(text).into_iter().map(|it| it.start..it.end);
    let comments = comment_spans(text).into_iter().map(|it| it.start..it.end);
    links.chain(comments).chain(tags(text)).collect()
}

/// The paired size tags of every line.
fn tags(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut from = 0;
    for line in text.split_inclusive('\n') {
        let tags = size_tags(line).into_iter();
        found.extend(tags.map(|tag| from + tag.start..from + tag.end));
        from += line.len();
    }
    found
}

/// The ranges no hit may touch, in order: all of a link but what it shows, `%%`, size tags
/// and web addresses.
pub(super) fn kept(text: &str) -> Vec<Range<usize>> {
    let mut kept = tags(text);
    for link in find_links(text) {
        let whole = text.get(link.start..link.end).unwrap_or_default();
        let shown = match (&link.target, whole.find('|')) {
            (_, Some(bar)) => link.start + bar + 1,
            (LinkTarget::Title(_), None) => link.start + 2,
            (LinkTarget::Page(_), None) => link.end - 2,
        };
        kept.push(link.start..shown);
        kept.push(link.end - 2..link.end);
    }
    for span in comment_spans(text) {
        let inside = span.start + 2;
        kept.push(span.start..inside);
        if text
            .get(inside..span.end)
            .is_some_and(|rest| rest.ends_with("%%"))
        {
            kept.push(span.end - 2..span.end);
        }
    }
    kept.extend(addresses(text));
    kept.sort_by_key(|range| (range.start, range.end));
    kept
}

/// Whether `at` shares a byte with one of the `kept` ranges.
pub(super) fn touches(kept: &[Range<usize>], at: &Range<usize>) -> bool {
    kept.iter()
        .take_while(|range| range.start < at.end)
        .any(|range| at.start < range.end)
}

/// Web and mail addresses, and where `[words](place)` leads: up to the next space or quote, or
/// a bracket that closes none of theirs.
fn addresses(text: &str) -> Vec<Range<usize>> {
    let until = |start: usize| {
        let rest = text.get(start..).unwrap_or_default();
        let mut open = 0_usize;
        let end = rest.find(|c: char| {
            let closes = c == ')' && open == 0;
            match c {
                '(' => open += 1,
                ')' => open = open.saturating_sub(1),
                _ => {},
            }
            closes || c.is_whitespace() || matches!(c, ']' | '>' | '"' | '”' | '»')
        });
        start..start + end.unwrap_or(rest.len())
    };
    let schemes = text.match_indices("://").map(|(at, _)| {
        let before = text.get(..at).unwrap_or_default();
        before
            .trim_end_matches(|c: char| c.is_ascii_alphanumeric())
            .len()
    });
    let bare = text.match_indices("www.").map(|(at, _)| at);
    let places = text.match_indices("](").map(|(at, _)| at + 2);
    let mails = text.match_indices('@').filter_map(|(at, _)| {
        let named = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '+');
        let before = text.get(..at)?;
        let start = before.trim_end_matches(named).len();
        let host = text.get(at + 1..)?.starts_with(char::is_alphanumeric);
        (start < at && host).then_some(start)
    });
    let starts = schemes.chain(bare).chain(places).chain(mails);
    starts.map(until).collect()
}
