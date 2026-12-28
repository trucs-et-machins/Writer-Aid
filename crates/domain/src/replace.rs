//! Finding a word or phrase to replace, and replacing the places the writer kept (ADR 0039).
//!
//! What markup needs to work is never matched and never changed: link targets and brackets,
//! `%%`, size tags and web addresses.

use core::ops::Range;

use crate::ids::PageId;
use crate::links::{LinkTarget, find_links, link_markup};
use crate::sizes::strip_sizes;

mod edge;
mod fit;
mod guard;
mod seek;

pub use self::fit::{Hint, fit, hint};
pub use self::guard::{EditedText, moved_to, reversed, usable};
pub use self::seek::{Doubt, Finder, Hit, Match};

/// One place to change: a hit's range, and what stands there afterwards.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    /// The bytes that go.
    pub at: Range<usize>,
    /// The text that comes.
    pub text: String,
}

/// `text` with `edits` made: in order, not overlapping, each on a hit of [`Finder::hits`].
///
/// A `[[Title]]` link keeps leading where it led and only shows the new words: `page_of` names
/// the page it reaches, else the title stays its target. A link left with nothing to show goes
/// whole, or it would show its page's title. `None` when an edit does not fit, or
/// when the result would open, close or break a link, a comment or a size tag.
pub fn replace_hits(
    text: &str,
    edits: &[Edit],
    page_of: impl Fn(&str) -> Option<PageId>,
) -> Option<EditedText> {
    let mut whole: Vec<Edit> = Vec::with_capacity(edits.len());
    let mut rest = edits;
    for link in find_links(text) {
        let start = rest.partition_point(|edit| edit.at.end <= link.start);
        let (before, others) = rest.split_at_checked(start)?;
        let (inside, after) =
            others.split_at_checked(others.partition_point(|edit| edit.at.start < link.end))?;
        whole.extend_from_slice(before);
        rest = after;
        if inside.is_empty() {
            continue;
        }
        let bar = text.get(link.start..link.end)?.find('|');
        let from = link.start + bar.map_or(2, |bar| bar + 1);
        let shown = spliced(text, from..link.end - 2, inside)?;
        let markup = match &link.target {
            _ if strip_sizes(&shown).trim().is_empty() => String::new(),
            LinkTarget::Title(title) if bar.is_none() => page_of(title).map_or_else(
                || format!("[[{title}|{}]]", shown.trim()),
                |page| link_markup(page, Some(&shown)),
            ),
            LinkTarget::Title(_) | LinkTarget::Page(_) => {
                whole.extend_from_slice(inside);
                continue;
            },
        };
        whole.push(Edit {
            at: link.start..link.end,
            text: markup,
        });
    }
    whole.extend_from_slice(rest);
    let body = spliced(text, 0..text.len(), &whole)?;
    guard::checked(text, body, &whole)
}

/// `text[within]` with `edits` made.
fn spliced(text: &str, within: Range<usize>, edits: &[Edit]) -> Option<String> {
    let mut out = String::with_capacity(within.len());
    let mut from = within.start;
    for edit in edits {
        out.push_str(text.get(from..edit.at.start)?);
        out.push_str(&edit.text);
        from = edit.at.end;
    }
    out.push_str(text.get(from..within.end)?);
    Some(out)
}

#[cfg(test)]
mod tests;
