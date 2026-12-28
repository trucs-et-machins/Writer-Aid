//! Splits a text into the passages a comparison works with.

use core::ops::Range;

use super::PassageKind;
use super::tokens::{Names, Shown, Token, tokens};
use crate::export::docx::lines::{Line, classify};
use crate::links::{Link, find_links};
use crate::markers::comment_spans;

/// A line with text, or several joined by a comment that runs over them.
#[derive(Clone, Debug)]
pub(super) struct Unit {
    /// What it is.
    pub(super) kind: PassageKind,
    /// Its bytes in the text, Markdown marks included, blank space around it not.
    pub(super) span: Range<usize>,
    /// Its words and punctuation.
    pub(super) tokens: Vec<Token>,
    /// Equal for passages that read the same.
    pub(super) name: u32,
    /// Its words' numbers, sorted, to see how much two passages share.
    pub(super) words: Vec<u32>,
    /// The same in reading order.
    pub(super) order: Vec<u32>,
}

/// The passages of `text`, in order.
pub(super) fn units(text: &str, shown: &dyn Fn(&Link) -> String, names: &mut Names) -> Vec<Unit> {
    let links: Vec<Shown> = find_links(text)
        .iter()
        .map(|link| (link.start..link.end, shown(link)))
        .collect();
    let notes = closed_comments(text);
    spans(text, &notes)
        .into_iter()
        .map(|span| unit(text, span, (&links, &notes), names))
        .collect()
}

/// The comments that are closed; an open `%%` is shown as typed.
fn closed_comments(text: &str) -> Vec<Range<usize>> {
    comment_spans(text)
        .into_iter()
        .map(|span| span.start..span.end)
        .filter(|span| {
            let end = text.get(span.start + 2..span.end);
            end.is_some_and(|rest| rest.ends_with("%%"))
        })
        .collect()
}

/// The bytes of each passage, trimmed.
fn spans(text: &str, notes: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut at = 0;
    let mut held: Option<usize> = None;
    let mut notes = notes.iter().peekable();
    for line in text.split_inclusive('\n') {
        let from = held.unwrap_or(at);
        at += line.len();
        while notes.next_if(|note| note.end <= at).is_some() {}
        if notes.peek().is_some_and(|note| note.start < at) {
            held = Some(from);
            continue;
        }
        held = None;
        let whole = text.get(from..at).unwrap_or_default().trim_end();
        let end = from + whole.len();
        let start = end - whole.trim_start().len();
        if start < end {
            found.push(start..end);
        }
    }
    found
}

fn unit(
    text: &str,
    span: Range<usize>,
    (links, notes): (&[Shown], &[Range<usize>]),
    names: &mut Names,
) -> Unit {
    let whole = text.get(span.clone()).unwrap_or_default();
    let (kind, content) = kind_of(whole);
    let start = span.end - content.len();
    let local = |range: &Range<usize>| {
        (range.start >= start && range.end <= span.end)
            .then(|| range.start - start..range.end - start)
    };
    let first_link = links.partition_point(|(range, _)| range.end <= start);
    let first_note = notes.partition_point(|range| range.end <= start);
    let links: Vec<Shown> = links
        .iter()
        .skip(first_link)
        .take_while(|(range, _)| range.start < span.end)
        .filter_map(|(range, label)| Some((local(range)?, label.clone())))
        .collect();
    let notes: Vec<Range<usize>> = notes
        .iter()
        .skip(first_note)
        .take_while(|range| range.start < span.end)
        .filter_map(local)
        .collect();
    let tokens = if kind == PassageKind::Break {
        Vec::new()
    } else {
        tokens(content, &links, &notes, names)
    };
    let order: Vec<u32> = tokens.iter().filter_map(|token| token.word).collect();
    let mut words = order.clone();
    words.sort_unstable();
    Unit {
        kind,
        span,
        name: names.passage(kind_number(kind), &tokens),
        tokens,
        words,
        order,
    }
}

/// What a passage is and its text without the mark that says so. A numbered item keeps its
/// number: it is how the line was typed, and part of what the reader sees.
fn kind_of(text: &str) -> (PassageKind, &str) {
    match classify(text) {
        Line::Rule => (PassageKind::Break, ""),
        Line::Heading(words) => {
            let level = text.len() - text.trim_start_matches('#').len();
            let level = u8::try_from(level).unwrap_or(6);
            (PassageKind::Heading(level), words)
        },
        Line::Quote(words) => (PassageKind::Quote, words),
        Line::Bullet(words) => (PassageKind::Item, words),
        Line::Number(..) | Line::Plain(_) => (PassageKind::Text, text),
    }
}

const fn kind_number(kind: PassageKind) -> u8 {
    match kind {
        PassageKind::Text => 0,
        PassageKind::Heading(level) => level,
        PassageKind::Quote => 10,
        PassageKind::Item => 11,
        PassageKind::Break => 12,
    }
}
