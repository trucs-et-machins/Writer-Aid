//! Finds the long passages a save took out of a page, from the text before and after.

use core::ops::Range;
use std::collections::BTreeSet;

use crate::words::count_words;

/// A passage is kept when it has more words than this.
pub const CUT_WORDS: u32 = 40;
/// Words in a row that must match for them to count as still there.
const ROW: usize = 5;
/// A gap of at most this many words still there does not end a passage: a repeated phrase.
const BRIDGE: usize = 20;
/// Kept words at most between a passage and the end of its paragraph for it to be taken whole.
const EDGE_WORDS: usize = 5;

/// What a save took out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gone {
    /// Where each long passage stood in the older text, in order.
    pub passages: Vec<Range<usize>>,
    /// Text only went, in one place: nothing came in.
    pub only_removed: bool,
}

/// The passages of more than [`CUT_WORDS`] words of `base` that `after` no longer has.
pub fn passages_gone(base: &str, after: &str) -> Gone {
    let (gone, came) = difference(base, after);
    let only_removed = came.is_empty() && !gone.is_empty();
    let small = gone.len() < 2 * usize::try_from(CUT_WORDS).unwrap_or(0);
    let passages = if small {
        Vec::new()
    } else if only_removed {
        let whole = trimmed(base, slide(base, gone));
        Some(whole)
            .filter(|it| is_long(base, it))
            .into_iter()
            .collect()
    } else {
        rewritten(base, &widened(base, gone), after)
    };
    Gone {
        passages,
        only_removed,
    }
}

/// The range of `base` that went and the range of `after` that came: what is left once the
/// shared start and end are taken off.
fn difference(base: &str, after: &str) -> (Range<usize>, Range<usize>) {
    let same = base.bytes().zip(after.bytes());
    let mut start = same.take_while(|(a, b)| a == b).count();
    while !(base.is_char_boundary(start) && after.is_char_boundary(start)) {
        start -= 1;
    }
    let most = base.len().min(after.len()) - start;
    let ends = base.bytes().rev().zip(after.bytes().rev()).take(most);
    let mut end = ends.take_while(|(a, b)| a == b).count();
    while !(base.is_char_boundary(base.len() - end) && after.is_char_boundary(after.len() - end)) {
        end -= 1;
    }
    (start..base.len() - end, start..after.len() - end)
}

fn part<'a>(text: &'a str, range: &Range<usize>) -> &'a str {
    text.get(range.clone()).unwrap_or_default()
}

fn is_long(text: &str, range: &Range<usize>) -> bool {
    count_words(part(text, range)) > CUT_WORDS
}

/// `range` without the blank space at its ends.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let inner = part(text, &range);
    let start = range.start + (inner.len() - inner.trim_start().len());
    start..start + inner.trim().len()
}

/// The same removal, moved to where a writer would say it was. Taking "The end. " out of
/// "The end. The boat" also reads as taking "end. The ": of the equal choices, the one that
/// starts a paragraph wins, else a sentence, else a word.
fn slide(text: &str, gone: Range<usize>) -> Range<usize> {
    let mut at = gone.clone();
    let mut best = (start_rank(text, at.start), gone);
    loop {
        let left = part(text, &(0..at.start)).chars().next_back();
        let last = part(text, &at).chars().next_back();
        let Some(moved) = left.filter(|_| left == last).map(char::len_utf8) else {
            return best.1;
        };
        at = at.start - moved..at.end - moved;
        let rank = start_rank(text, at.start);
        if rank > best.0 {
            best = (rank, at.clone());
        }
    }
}

/// How good a start `at` is: 3 a paragraph, 2 a sentence, 1 a word, 0 inside a word.
fn start_rank(text: &str, at: usize) -> u8 {
    let mut before = part(text, &(0..at)).chars().rev();
    match before.next() {
        None | Some('\n') => 3,
        Some(blank) if blank.is_whitespace() => {
            let ends = |c: char| matches!(c, '.' | '!' | '?' | '…' | '”' | '"' | '»');
            before.next().map_or(1, |c| if ends(c) { 2 } else { 1 })
        },
        Some(_) => 0,
    }
}

/// `gone` with the words it starts and ends in, and up to [`EDGE_WORDS`] more on each side
/// when they complete a paragraph: the texts may share a passage's first words by chance.
fn widened(text: &str, gone: Range<usize>) -> Range<usize> {
    let head = part(text, &(0..gone.start));
    let tail = part(text, &(gone.end..text.len()));
    let line = head.rfind('\n').map_or(0, |at| at + 1);
    let word = head.trim_end_matches(|c: char| !c.is_whitespace()).len();
    let near = |between: &str| between.split_whitespace().count() <= EDGE_WORDS;
    let start = if near(part(head, &(line..head.len()))) {
        line
    } else {
        word
    };
    let line_end = tail.find('\n').unwrap_or(tail.len());
    let word_end = tail.find(char::is_whitespace).unwrap_or(tail.len());
    let end = if near(part(tail, &(0..line_end))) {
        line_end
    } else {
        word_end
    };
    start..gone.end + end
}

/// The words of `text[range]`, each with its place in `text`.
fn words<'a>(text: &'a str, range: &Range<usize>) -> Vec<(Range<usize>, &'a str)> {
    let mut at = range.start;
    part(text, range)
        .split_inclusive(char::is_whitespace)
        .filter_map(|piece| {
            let start = at;
            at += piece.len();
            let word = piece.trim_end();
            (!word.is_empty()).then(|| (start..start + word.len(), word))
        })
        .collect()
}

/// When text came in as well: the stretches of `gone` most of whose words are not in `after`.
fn rewritten(base: &str, gone: &Range<usize>, after: &str) -> Vec<Range<usize>> {
    let old = words(base, gone);
    let there = still_there(&old, after);
    let mut found = Vec::new();
    let mut stretch: Option<Stretch> = None;
    for (index, stays) in there.into_iter().enumerate() {
        if stays {
            if stretch.as_ref().is_some_and(|it| index - it.last > BRIDGE) {
                found.extend(stretch.take());
            }
        } else {
            let open = stretch.get_or_insert(Stretch {
                first: index,
                last: index,
                lost: 0,
            });
            open.last = index;
            open.lost += 1;
        }
    }
    found.extend(stretch);
    found
        .into_iter()
        .filter(|it| it.lost * 2 > it.last - it.first + 1)
        .filter_map(|it| Some(old.get(it.first)?.0.start..old.get(it.last)?.0.end))
        .filter(|range| is_long(base, range))
        .collect()
}

/// Words that went, from the `first` to the `last`, `lost` of them not in the new text.
struct Stretch {
    first: usize,
    last: usize,
    lost: usize,
}

/// For each of the `old` words, whether it stands in `after` inside the same row of words.
fn still_there(old: &[(Range<usize>, &str)], after: &str) -> Vec<bool> {
    let old: Vec<&str> = old.iter().map(|(_, word)| *word).collect();
    let rows: BTreeSet<&[&str]> = old.windows(ROW).collect();
    let new: Vec<&str> = after.split_whitespace().collect();
    let kept: BTreeSet<&[&str]> = new.windows(ROW).filter(|row| rows.contains(row)).collect();
    let mut there = vec![false; old.len()];
    for (index, row) in old.windows(ROW).enumerate() {
        if kept.contains(row)
            && let Some(marked) = there.get_mut(index..index + ROW)
        {
            marked.fill(true);
        }
    }
    there
}

#[cfg(test)]
mod tests;
