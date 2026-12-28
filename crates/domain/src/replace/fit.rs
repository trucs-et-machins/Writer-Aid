//! The new words as they stand in one place: capitals, and what may read wrong around them.

use super::edge::{elided, is_apostrophe, last_word};

/// Something next to a hit that may read wrong with the new words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hint {
    /// `d’Iris` → `d’Maeve`, or `de Maeve` → `de Iris`.
    Elision,
    /// `Iris’ coat` → `Maeve’ coat`.
    Possessive,
}

/// French words that are elided before a vowel; those English shares are left out.
const FULL: [&str; 7] = ["de", "que", "le", "la", "jusque", "lorsque", "puisque"];

/// The new words where `found` stands, `typed` being what the writer looked for.
///
/// Exactly as written, unless the capitals of `found` differ from what was typed:
/// then all capitals, a first capital or none are kept.
pub fn fit(found: &str, typed: &str, with: &str) -> String {
    let typed = typed.trim();
    let (shape, wanted) = (Shape::of(found), Shape::of(typed));
    if shape == wanted {
        return with.to_owned();
    }
    match shape {
        Shape::Upper => with.to_uppercase(),
        Shape::Lower => with.to_lowercase(),
        Shape::Capital if wanted == Shape::Lower => capitalised(with),
        Shape::Capital if (wanted, Shape::of(with)) == (Shape::Upper, Shape::Upper) => {
            capitalised(&with.to_lowercase())
        },
        Shape::Capital | Shape::Mixed => with.to_owned(),
    }
}

/// How a text is written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// No capitals.
    Lower,
    /// Starts with a capital.
    Capital,
    /// Two letters or more, all capitals.
    Upper,
    /// Capitals further on only.
    Mixed,
}

impl Shape {
    fn of(text: &str) -> Self {
        let cased = |c: &char| c.is_uppercase() || c.is_lowercase();
        let mut letters = text.chars().filter(cased);
        let first = letters.next().is_some_and(char::is_uppercase);
        let others = letters.clone().count();
        if first && others > 0 && letters.clone().all(char::is_uppercase) {
            Self::Upper
        } else if first {
            Self::Capital
        } else if letters.any(char::is_uppercase) {
            Self::Mixed
        } else {
            Self::Lower
        }
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(chars).collect()
}

/// What may read wrong once `new` stands for `found` between `before` and `after`.
pub fn hint(before: &str, found: &str, new: &str, after: &str) -> Option<Hint> {
    let (was, is) = (starts_soft(found), starts_soft(new));
    let full = || {
        let word = last_word(before.trim_end_matches([' ', '\u{a0}'])).to_lowercase();
        before.ends_with([' ', '\u{a0}']) && FULL.contains(&word.as_str())
    };
    if (elided(before).is_some() && !is) || (!was && is && full()) {
        return Some(Hint::Elision);
    }
    let mut next = after.chars();
    let bare = next.next().is_some_and(is_apostrophe)
        && next.next() == Some(' ')
        && next.next().is_some_and(char::is_lowercase);
    let hisses = |text: &str| text.to_lowercase().ends_with(['s', 'x', 'z']);
    (bare && hisses(found) && !hisses(new)).then_some(Hint::Possessive)
}

/// Whether a word starts with a vowel or an `h`, before which French elides.
fn starts_soft(word: &str) -> bool {
    use unicode_normalization::UnicodeNormalization as _;
    let first = word.nfd().next();
    first.is_some_and(|c| "aeiouyhœæ".contains(c.to_ascii_lowercase()) || matches!(c, 'Œ' | 'Æ'))
}
