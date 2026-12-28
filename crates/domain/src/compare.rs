//! Compares two versions of a text the way an author reads them (ADR 0040).
//!
//! The result is one page of prose: whole paragraphs in order, the words that changed inside
//! them, and paragraphs that only moved said to have moved. It knows nothing about where the
//! two versions come from.
//!
//! The work is bounded ([`align::Budget`], [`pairs`]): a text too different or too long is
//! shown with coarser changes, never wrong ones, and never late.

mod align;
mod assemble;
mod pairs;
mod restore;
mod runs;
mod tokens;
mod units;

use core::ops::Range;

use serde::{Deserialize, Serialize};

pub use self::restore::{bring_back, can_bring_back};
use crate::links::Link;

/// Bytes `start..end` of one of the two texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// Where it starts.
    pub start: usize,
    /// Just past its end.
    pub end: usize,
}

impl Span {
    const fn of(range: &Range<usize>) -> Self {
        Self {
            start: range.start,
            end: range.end,
        }
    }
}

/// What a passage is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassageKind {
    /// A paragraph.
    Text,
    /// A `#` heading of this level (1 to 6).
    Heading(u8),
    /// A `>` quote.
    Quote,
    /// A bulleted list item.
    Item,
    /// A scene break: it has no words.
    Break,
}

/// What happened to a passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    /// In both, at the same place; quote marks or spaces may have another style.
    Same,
    /// In both, with other words, another look, or split or joined.
    Reworded,
    /// Only in the newer text.
    Added,
    /// Only in the older text.
    Removed,
    /// It stands here in the newer text; the numbered passage of the comparison marks where it
    /// stood in the older one. `runs` show the words that changed too, if any.
    MovedHere(usize),
    /// It stood here in the older text; the numbered passage of the comparison shows it.
    MovedAway(usize),
}

/// Which of the two texts a run of words is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Both.
    Both,
    /// Only the older one.
    Old,
    /// Only the newer one.
    New,
}

/// How words look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// `*italic*`.
    Italic,
    /// `**bold**`.
    Bold,
    /// `~~struck~~` by the writer.
    Strike,
    /// `<big>` text.
    Big,
    /// `<small>` text.
    Small,
    /// Inside a `%%comment%%`.
    Note,
}

/// Words with one look, in one or both texts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// The words as shown: links as their visible text, no Markdown marks. A line break is a
    /// paragraph that was split (`New`) or joined (`Old`) there.
    pub text: String,
    /// Which text has them.
    pub side: Side,
    /// How they look, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<Style>,
}

/// One paragraph, heading, quote, list item or scene break of the comparison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// What it is, in the newer text if it is there.
    pub kind: PassageKind,
    /// What it was before, if that was something else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind_was: Option<PassageKind>,
    /// What happened to it.
    pub change: Change,
    /// Its words, in reading order.
    pub runs: Vec<Run>,
    /// Where it stands in the older text.
    pub was: Option<Span>,
    /// Where it stands in the newer text.
    pub now: Option<Span>,
}

/// Two texts compared.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    /// Every passage of both texts, in reading order.
    pub passages: Vec<Passage>,
    /// How many passages counted as the same differ in the style of quote marks, spaces or dots.
    pub restyled: usize,
}

/// Compares `old` with `new`. `shown` gives the words a link shows.
///
/// Every passage of `new`, and every one of `old`, is in exactly one passage of the answer
/// (a moved one also has a [`Change::MovedAway`] at its old place), in its own order.
pub fn compare(old: &str, new: &str, shown: &dyn Fn(&Link) -> String) -> Comparison {
    let mut names = tokens::Names::default();
    let old_units = units::units(old, shown, &mut names);
    let new_units = units::units(new, shown, &mut names);
    let mut budget = align::Budget::default();
    let pairs = pairs::pairs(&old_units, &new_units, &mut budget);
    assemble::assemble(&old_units, &new_units, &pairs, &mut budget)
}

#[cfg(test)]
mod tests;
