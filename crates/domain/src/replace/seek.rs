//! Where a word or phrase stands in a text.

use core::ops::Range;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

use super::edge::{Edge, after, before, is_letter};
use super::guard;

/// Why a hit may not be meant: it is shown, but starts unticked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    /// Part of a compound or another name: `Vane-Tempest`, `O’Neill`.
    Compound,
    /// A name was typed with a capital, and this is a common word without one.
    Lowercase,
    /// It already stands inside the new words: `Iris` of `Iris Vane`.
    AlreadyNew,
}

/// A place where the words stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Its bytes; a possessive `’s` and an elision `d’` stay outside.
    pub at: Range<usize>,
    /// Why it may not be meant.
    pub doubt: Option<Doubt>,
}

/// How strictly words are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Match {
    /// Leave out the words found inside longer ones.
    pub whole_words: bool,
    /// Only what is written with the same capitals.
    pub same_case: bool,
}

/// The words to look for, and how.
#[derive(Clone)]
pub struct Finder {
    words: Vec<char>,
    how: Match,
    /// Typed with a capital first letter.
    capital: bool,
}

/// One compared character of a text, and the bytes it was read from.
struct Unit {
    c: char,
    at: Range<usize>,
}

impl Finder {
    /// Looks for `words`, blank space around them left out; `None` when nothing is left.
    ///
    /// Any space matches any other (also non-breaking), a straight apostrophe a curly one,
    /// and an accented letter the same letter however it is stored. Accents count.
    pub fn new(words: &str, how: Match) -> Option<Self> {
        let words = words.trim();
        let units = units(words, how.same_case);
        (!units.is_empty()).then(|| Self {
            words: units.into_iter().map(|unit| unit.c).collect(),
            how,
            capital: words.chars().next().is_some_and(char::is_uppercase),
        })
    }

    /// Every place in `text`, in order, never overlapping, and never where markup needs the
    /// characters: link targets, `%%`, size tags, web addresses.
    ///
    /// Of a `[[Title]]` link the title is searched, since that is what it shows.
    pub fn hits(&self, text: &str) -> Vec<Hit> {
        let units = units(text, self.how.same_case);
        let kept = guard::kept(text);
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(rest) = units.get(from..).filter(|rest| !rest.is_empty()) {
            let hit = self
                .range(text, rest)
                .filter(|at| !guard::touches(&kept, at))
                .and_then(|at| self.judged(text, at));
            if let Some(hit) = hit {
                found.push(hit);
                from += self.words.len();
            } else {
                from += 1;
            }
        }
        found
    }

    /// Whether `at` in `text` is already the part of `with` that holds the words.
    pub fn is_new(&self, text: &str, at: &Range<usize>, with: &str) -> bool {
        let new = with.to_lowercase();
        self.hits(with).into_iter().any(|hit| {
            let start = at.start.checked_sub(hit.at.start);
            let there = start.and_then(|start| text.get(start..start + with.len()));
            hit.at.len() < with.len() && there.is_some_and(|there| there.to_lowercase() == new)
        })
    }

    /// The bytes of the words if `rest` starts with them, on whole characters.
    fn range(&self, text: &str, rest: &[Unit]) -> Option<Range<usize>> {
        let same = rest.get(..self.words.len())?;
        if !same.iter().zip(&self.words).all(|(unit, c)| unit.c == *c) {
            return None;
        }
        let at = same.first()?.at.start..same.last()?.at.end;
        let inside_first = is_combining_mark(same.first()?.c);
        let goes_on = rest
            .get(self.words.len())
            .is_some_and(|next| next.at.start < at.end);
        let marked = text.get(at.end..)?.starts_with(is_combining_mark);
        (!inside_first && !goes_on && !marked).then_some(at)
    }

    /// The hit at `at`, unless it is only a part of a word.
    fn judged(&self, text: &str, at: Range<usize>) -> Option<Hit> {
        let found = text.get(at.clone())?;
        let mut doubt = None;
        if self.how.whole_words {
            let start = found.chars().next().filter(|c| is_letter(*c));
            let end = found.chars().next_back().filter(|c| is_letter(*c));
            let edges = [
                start.map_or(Edge::Open, |_| before(text.get(..at.start).unwrap_or(""))),
                end.map_or(Edge::Open, |_| after(text.get(at.end..).unwrap_or(""))),
            ];
            if edges.contains(&Edge::Inside) {
                return None;
            }
            if edges.contains(&Edge::Joined) {
                doubt = Some(Doubt::Compound);
            }
        }
        let small = found.chars().next().is_some_and(char::is_lowercase);
        if doubt.is_none() && self.capital && small {
            doubt = Some(Doubt::Lowercase);
        }
        Some(Hit { at, doubt })
    }
}

impl core::fmt::Debug for Finder {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Finder")
            .field("how", &self.how)
            .finish_non_exhaustive()
    }
}

/// `text` as compared: accents apart from their letters, one kind of space, apostrophe and
/// hyphen, spaces in a row as one, and lowercase unless the case counts.
fn units(text: &str, same_case: bool) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::with_capacity(text.len());
    for (start, c) in text.char_indices() {
        let at = start..start + c.len_utf8();
        if is_space(c) {
            match units.last_mut() {
                Some(last) if last.c == ' ' => last.at.end = at.end,
                _ => units.push(Unit { c: ' ', at }),
            }
            continue;
        }
        for part in core::iter::once(plain(c)).nfd() {
            if same_case {
                units.push(Unit {
                    c: part,
                    at: at.clone(),
                });
            } else {
                units.extend(part.to_lowercase().map(|small| Unit {
                    c: small,
                    at: at.clone(),
                }));
            }
        }
    }
    units
}

/// Whether a character is a space inside a line, breaking or not.
const fn is_space(c: char) -> bool {
    c.is_whitespace()
        && !matches!(
            c,
            '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
}

/// The plain form of the apostrophes and hyphens a word can hold.
const fn plain(c: char) -> char {
    match c {
        '’' | '\u{2bc}' => '\'',
        '\u{2010}' | '\u{2011}' => '-',
        other => other,
    }
}
