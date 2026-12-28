//! Whether a word ends where a hit does: possessives, elisions, compounds.

use unicode_normalization::char::is_combining_mark;

use crate::mentions::{ELISIONS, is_word};

/// What stands right before or after a hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    /// The word ends here.
    Open,
    /// Another word is tied to it by a hyphen or an apostrophe.
    Joined,
    /// The word goes on.
    Inside,
}

/// What may follow an apostrophe after a name: `Iris’s`, `Iris’d`, `Iris’ll`.
const ENDINGS: [&str; 6] = ["s", "d", "ll", "re", "ve", "m"];

/// Whether a character is part of a word, accents stored apart included.
pub(super) fn is_letter(c: char) -> bool {
    is_word(c) || is_combining_mark(c)
}

/// Whether a character is an apostrophe, straight or curly.
pub(super) const fn is_apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | '\u{2bc}')
}

const fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '\u{2010}' | '\u{2011}')
}

/// The word `text` ends with, if any.
pub(super) fn last_word(text: &str) -> &str {
    let stem = text.trim_end_matches(is_letter);
    text.get(stem.len()..).unwrap_or_default()
}

/// The elided word right before a hit: `d` of `d’Iris`.
pub(super) fn elided(before: &str) -> Option<&str> {
    let stem = last_word(before.strip_suffix(is_apostrophe)?);
    ELISIONS
        .contains(&stem.to_lowercase().as_str())
        .then_some(stem)
}

/// The edge between `text` and a hit after it.
pub(super) fn before(text: &str) -> Edge {
    let mut chars = text.chars().rev();
    match chars.next() {
        Some(c) if is_letter(c) => Edge::Inside,
        Some(c) if is_apostrophe(c) => {
            let stem = last_word(text.trim_end_matches(is_apostrophe));
            if stem.is_empty() || elided(text).is_some() {
                Edge::Open
            } else {
                Edge::Joined
            }
        },
        Some(c) if is_hyphen(c) && chars.next().is_some_and(is_letter) => Edge::Joined,
        _ => Edge::Open,
    }
}

/// The edge between a hit and the `text` after it. `Don` is not a word of `Don’t`.
pub(super) fn after(text: &str) -> Edge {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if is_letter(c) => Edge::Inside,
        Some(c) if is_apostrophe(c) => {
            let rest = chars.as_str();
            let ending = rest.trim_start_matches(is_letter);
            let ending = rest.get(..rest.len() - ending.len()).unwrap_or_default();
            let ending = ending.to_lowercase();
            if ending.is_empty() || ENDINGS.contains(&ending.as_str()) {
                Edge::Open
            } else if ending == "t" {
                Edge::Inside
            } else {
                Edge::Joined
            }
        },
        Some(c) if is_hyphen(c) && chars.next().is_some_and(is_letter) => Edge::Joined,
        _ => Edge::Open,
    }
}
