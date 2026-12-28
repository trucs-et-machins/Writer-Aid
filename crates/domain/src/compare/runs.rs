//! The words that changed inside a passage, made calm to read.

use core::ops::Range;

use super::align::{Budget, align};
use super::tokens::Token;
use super::{Run, Side};

/// A stretch of at most this many unchanged words between two bigger changes joins them: a
/// lone "the" that happens to be in both wordings would only make the reader stumble.
const CALM: usize = 3;

/// A stretch both versions have, or one where they differ.
#[derive(Clone, Debug)]
struct Piece {
    same: bool,
    old: Range<usize>,
    new: Range<usize>,
}

/// All of `tokens` on one side.
pub(super) fn all(tokens: &[Token], side: Side) -> Vec<Run> {
    let mut runs = Vec::new();
    extend(&mut runs, tokens, side);
    runs
}

/// `old` and `new` as one text: what both have, what went, what came. What both have is
/// written as in `new`.
pub(super) fn compared(old: &[Token], new: &[Token], budget: &mut Budget) -> Vec<Run> {
    let mut runs = Vec::new();
    let pieces = calm(old, new, pieces(old, new, budget));
    let mut after = pieces.iter().skip(1);
    for piece in pieces.iter().cloned() {
        let went_next = after.next().is_some_and(|next| !next.old.is_empty());
        let came = new.get(piece.new).unwrap_or_default();
        if piece.same {
            extend(&mut runs, came, Side::Both);
            let last = old.get(piece.old).and_then(<[Token]>::last);
            if let (true, Some(run), Some(last)) = (went_next, runs.last_mut(), last) {
                spaced_as(&mut run.text, &last.text);
            }
        } else {
            extend(&mut runs, old.get(piece.old).unwrap_or_default(), Side::Old);
            extend(&mut runs, came, Side::New);
        }
    }
    runs
}

/// Gives `text` the blank space at the end of `other`: the words after it are from there.
fn spaced_as(text: &mut String, other: &str) {
    text.truncate(text.trim_end().len());
    text.push_str(other.get(other.trim_end().len()..).unwrap_or_default());
}

fn extend(runs: &mut Vec<Run>, tokens: &[Token], side: Side) {
    for token in tokens {
        match runs.last_mut() {
            Some(run) if run.side == side && run.styles == token.styles => {
                run.text.push_str(&token.text);
            },
            _ => runs.push(Run {
                text: token.text.clone(),
                side,
                styles: token.styles.clone(),
            }),
        }
    }
}

fn pieces(old: &[Token], new: &[Token], budget: &mut Budget) -> Vec<Piece> {
    let names = |tokens: &[Token]| tokens.iter().map(|it| it.name).collect::<Vec<u32>>();
    let shared = align(&names(old), &names(new), budget);
    let mut out: Vec<Piece> = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (x, y) in shared {
        add(&mut out, false, i..x, j..y);
        (i, j) = (x + 1, y + 1);
        add(&mut out, true, x..i, y..j);
    }
    add(&mut out, false, i..old.len(), j..new.len());
    out
}

/// Adds a stretch, unless it is empty, to the last one if that is of the same sort.
fn add(out: &mut Vec<Piece>, same: bool, old: Range<usize>, new: Range<usize>) {
    match out.last_mut() {
        _ if old.is_empty() && new.is_empty() => {},
        Some(last) if last.same == same => {
            last.old.end = old.end;
            last.new.end = new.end;
        },
        _ => out.push(Piece { same, old, new }),
    }
}

/// Joins changes that only a few common words keep apart.
fn calm(old: &[Token], new: &[Token], pieces: Vec<Piece>) -> Vec<Piece> {
    let letters = |tokens: &[Token], range: &Range<usize>| -> usize {
        let part = tokens.get(range.clone()).unwrap_or_default();
        part.iter().map(|token| token.text.trim().len()).sum()
    };
    let weight = |it: &Piece| letters(old, &it.old).max(letters(new, &it.new));
    let words = |it: &Piece| {
        let part = new.get(it.new.clone()).unwrap_or_default();
        part.iter().filter(|token| token.word.is_some()).count()
    };
    let mut out: Vec<Piece> = Vec::new();
    for piece in pieces {
        let mut last = piece;
        while !last.same
            && let [.., before, between] = out.as_slice()
            && words(between) <= CALM
            && weight(between) <= weight(before).min(weight(&last))
        {
            last = Piece {
                same: false,
                old: before.old.start..last.old.end,
                new: before.new.start..last.new.end,
            };
            out.truncate(out.len() - 2);
        }
        out.push(last);
    }
    out
}
