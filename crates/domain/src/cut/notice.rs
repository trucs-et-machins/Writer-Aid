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
        let whole = whole_words(base, trimmed(base, slide(base, gone)));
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
    cut_words(part(text, range)) > CUT_WORDS
}

/// Words of a passage. Those in `%%comments%%` count too: a cut may start or end inside one,
/// and a note is writing as well.
pub fn cut_words(passage: &str) -> u32 {
    count_words(&passage.replace("%%", " "))
}

/// `range` without the blank space at its ends.
fn trimmed(text: &str, range: Range<usize>) -> Range<usize> {
    let inner = part(text, &range);
    let start = range.start + (inner.len() - inner.trim_start().len());
    start..start + inner.trim().len()
}

/// `range` with the rest of the words it starts and ends in.
fn whole_words(text: &str, range: Range<usize>) -> Range<usize> {
    let head = part(text, &(0..range.start));
    let tail = part(text, &(range.end..text.len()));
    let start = head.trim_end_matches(|c: char| !c.is_whitespace()).len();
    let more = tail.find(char::is_whitespace).unwrap_or(tail.len());
    start..range.end + more
}

/// The same removal, moved to where a writer would say it was. Taking "The end. " out of
/// "The end. The boat" also reads as taking "end. The ": of the equal choices, the one that
/// starts a paragraph wins, else a sentence, else a word.
fn slide(text: &str, gone: Range<usize>) -> Range<usize> {
    let mut at = gone.clone();
    let mut best = (rank(text, &at), gone);
    loop {
        let left = part(text, &(0..at.start)).chars().next_back();
        let last = part(text, &at).chars().next_back();
        let Some(moved) = left.filter(|_| left == last).map(char::len_utf8) else {
            return best.1;
        };
        at = at.start - moved..at.end - moved;
        let better = rank(text, &at);
        if better > best.0 {
            best = (better, at.clone());
        }
    }
}

/// How well `range` reads as a passage: it ends with a word, and starts well.
fn rank(text: &str, range: &Range<usize>) -> u8 {
    let last = part(text, range).chars().next_back();
    let next = part(text, &(range.end..text.len())).chars().next();
    let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
    start_rank(text, range.start) + if blank(last) || blank(next) { 2 } else { 0 }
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
    let word = whole_words(text, gone.clone());
    let near = |between: &str| between.split_whitespace().count() <= EDGE_WORDS;
    let start = if near(part(head, &(line..head.len()))) {
        line
    } else {
        word.start
    };
    let line_end = tail.find('\n').unwrap_or(tail.len());
    let end = if near(part(tail, &(0..line_end))) {
        gone.end + line_end
    } else {
        word.end
    };
    start..end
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

/// When text came in as well: the stretches of `gone` whose words are not in `after`.
fn rewritten(base: &str, gone: &Range<usize>, after: &str) -> Vec<Range<usize>> {
    let old = words(base, gone);
    let mut stretches: Vec<Stretch> = Vec::new();
    for run in lost_runs(&still_there(&old, after)) {
        match stretches.last_mut() {
            Some(open) if open.goes_on_with(&run) => {
                open.last = run.last;
                open.lost += run.lost;
            },
            _ => stretches.push(run),
        }
    }
    stretches
        .into_iter()
        .filter_map(|it| Some(old.get(it.first)?.0.start..old.get(it.last)?.0.end))
        .map(|range| widened(base, range))
        .filter(|range| is_long(base, range))
        .collect()
}

/// Words that went, from the `first` to the `last`, `lost` of them not in the new text.
struct Stretch {
    first: usize,
    last: usize,
    lost: usize,
}

impl Stretch {
    /// Whether `next` is the same passage: what stayed between them is a phrase, shorter than
    /// what went on either side. So small changes nearby never join, or hide, a passage.
    fn goes_on_with(&self, next: &Self) -> bool {
        let gap = next.first - self.last - 1;
        gap <= BRIDGE && gap <= self.lost.min(next.lost)
    }
}

/// The unbroken runs of words that are not `there` any more.
fn lost_runs(there: &[bool]) -> Vec<Stretch> {
    let mut runs: Vec<Stretch> = Vec::new();
    for (index, _) in there.iter().enumerate().filter(|(_, stays)| !**stays) {
        match runs.last_mut() {
            Some(run) if run.last + 1 == index => {
                run.last = index;
                run.lost += 1;
            },
            _ => runs.push(Stretch {
                first: index,
                last: index,
                lost: 1,
            }),
        }
    }
    runs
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
