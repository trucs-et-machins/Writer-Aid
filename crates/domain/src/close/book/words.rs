//! The capitalised words of the manuscript and where they stand.

use std::collections::{BTreeMap, BTreeSet};

use super::super::letters;
use crate::names::{Found, runs};

/// A capitalised word where it stands, with the capitalised words around it.
#[derive(Clone, Copy)]
pub(super) struct Seen<'a> {
    pub(super) found: Found,
    pub(super) before: Option<&'a str>,
    pub(super) after: Option<&'a str>,
}

/// Every capitalised word of the text with its places.
pub(super) type Words<'a> = BTreeMap<&'a str, Vec<Seen<'a>>>;

/// Every capitalised word of the text with its places, and two words that are one in a name
/// (`Port Ervel` for `Port-Ervel`) as one.
pub(super) fn capitalised<'a>(bodies: &[&'a str], names: &[Vec<&str>]) -> Words<'a> {
    let whole: BTreeSet<Vec<char>> = names.iter().flatten().map(|word| letters(word)).collect();
    let mut seen = Words::new();
    for (index, body) in bodies.iter().enumerate() {
        runs(body, index, usize::MAX, |_, run| {
            let words = spans(body, run);
            let text = |at: usize| {
                let word = words.get(at)?;
                body.get(word.start..word.end)
            };
            for (at, found) in words.iter().enumerate() {
                let before = at.checked_sub(1).and_then(text);
                if let Some(word) = text(at) {
                    let after = text(at + 1);
                    let place = Seen {
                        found: *found,
                        before,
                        after,
                    };
                    seen.entry(word).or_default().push(place);
                }
                let Some(next) = words.get(at + 1) else {
                    continue;
                };
                let found = Found {
                    end: next.end,
                    ..*found
                };
                let pair = body.get(found.start..found.end).unwrap_or_default();
                if whole.contains(&letters(pair)) {
                    let after = text(at + 2);
                    let place = Seen {
                        found,
                        before,
                        after,
                    };
                    seen.entry(pair).or_default().push(place);
                }
            }
        });
    }
    seen
}

/// The words of a run of capitalised words.
fn spans(body: &str, run: Found) -> Vec<Found> {
    let text = body.get(run.start..run.end).unwrap_or_default();
    let mut from = 0;
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let start = from
            + text
                .get(from..)
                .and_then(|rest| rest.find(word))
                .unwrap_or(0);
        from = start + word.len();
        words.push(Found {
            start: run.start + start,
            end: run.start + from,
            initial: run.initial && start == 0,
            ..run
        });
    }
    words
}
