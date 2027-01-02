//! How close two names are: the same but for accents, spelled alike, or one letter apart
//! (ADR 0046).
//!
//! `Eloise` and `Éloïse` are the same, `Thessalie` and `Thessaly` sound alike, `Gullmare` is one
//! letter from `Gullmere`. Two names that close are often both meant (`Maren`, `Marin`), so the
//! finder of slips asks more ([`is_slip`]) than the question asked when a page is named.

mod book;

pub use self::book::{Slip, find_slips};

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// Fewest letters of a name whose slips are looked for.
const SHORTEST: usize = 5;
/// Fewest letters of a name for a slip of one letter that changes how it sounds.
const SHORTEST_LETTER: usize = 7;
/// Fewest letters of a name for a slip on its last letter.
const SHORTEST_ENDING: usize = 8;

/// How close two different spellings are, closest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Close {
    /// Only accents, capitals, apostrophes, hyphens or spaces differ.
    Same,
    /// The letters differ, the sound does not, or two letters changed places.
    Sound,
    /// One letter is missing, added or another one.
    Letter,
}

/// How close `a` is to `b`; `None` when they are written the same, or too far apart.
pub fn close(a: &str, b: &str) -> Option<Close> {
    let (one, two) = (letters(a), letters(b));
    if a == b || one.is_empty() || two.is_empty() {
        return None;
    }
    if one == two {
        return Some(Close::Same);
    }
    let (heard, other) = (sound(&one), sound(&two));
    if swapped(&one, &two) || heard == other {
        return Some(Close::Sound);
    }
    (one_apart(&one, &two) || one_apart(&heard, &other)).then_some(Close::Letter)
}

/// Whether `word`, seen in the text, may be a slip for `name`: [`close`], and not one of the
/// ways two people are told apart (a short name, another ending, a plural, another first letter).
pub fn is_slip(word: &str, name: &str) -> Option<Close> {
    let how = close(word, name)?;
    let (slip, right) = (letters(word), letters(name));
    let same_start = slip.first() == right.first() || swapped(&slip, &right);
    let long = match how {
        Close::Same | Close::Sound => SHORTEST,
        Close::Letter => SHORTEST_LETTER,
    };
    let same_end = how < Close::Letter || ends_alike(&slip, &right);
    (right.len() >= long && same_start && same_end).then_some(how)
}

/// Whether `slip` ends as `right` does. A long name may have lost its last letter, or have
/// another consonant there; `Louise`, `Erika` and `Vanes` are not slips of `Louis`, `Erik`, `Vane`.
fn ends_alike(slip: &[char], right: &[char]) -> bool {
    let vowel = |c: Option<&char>| matches!(c, Some('a' | 'e' | 'i' | 'o' | 'u' | 'y'));
    let long = right.len() >= SHORTEST_ENDING;
    if slip.strip_prefix(right).is_some() {
        return false;
    }
    if right.strip_prefix(slip).is_some() {
        return long;
    }
    slip.last() == right.last() || long && !vowel(slip.last()) && !vowel(right.last())
}

/// The letters of a name, lowercase, without accents, apostrophes, hyphens and spaces.
pub(crate) fn letters(name: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(name.len());
    for c in name.nfd().filter(|c| !is_combining_mark(*c)) {
        match c {
            'œ' | 'Œ' => out.extend(['o', 'e']),
            'æ' | 'Æ' => out.extend(['a', 'e']),
            c if c.is_alphanumeric() => out.extend(c.to_lowercase()),
            _ => {},
        }
    }
    out
}

/// Roughly how `letters` are said, in English or French: `ph` as `f`, `k` as `c`, `y` as `i`,
/// double letters once, and one sound for the endings `-y`, `-ie`, `-ey` and `-i`.
fn sound(letters: &[char]) -> Vec<char> {
    let mut out: Vec<char> = Vec::with_capacity(letters.len());
    for (at, &c) in letters.iter().enumerate() {
        let next = letters.get(at + 1).copied();
        let heard = match (c, next) {
            ('p', Some('h')) => 'f',
            ('h', _) if at > 0 && letters.get(at - 1) == Some(&'p') => continue,
            ('c', Some('e' | 'i' | 'y')) | ('z', _) => 's',
            ('k' | 'q', _) => 'c',
            ('y', _) => 'i',
            _ => c,
        };
        if out.last() != Some(&heard) {
            out.push(heard);
        }
    }
    if let Some(stem) = out
        .strip_suffix(&['i', 'e'])
        .or_else(|| out.strip_suffix(&['e', 'i']))
    {
        let mut stem = stem.to_vec();
        stem.push('i');
        return stem;
    }
    out
}

/// Whether two neighbouring letters changed places.
fn swapped(a: &[char], b: &[char]) -> bool {
    let Some(at) = a.iter().zip(b).position(|(x, y)| x != y) else {
        return false;
    };
    a.len() == b.len()
        && a.get(at) == b.get(at + 1)
        && a.get(at + 1) == b.get(at)
        && a.get(at + 2..) == b.get(at + 2..)
}

/// Whether one letter is missing, added or another one.
fn one_apart(a: &[char], b: &[char]) -> bool {
    let (short, long) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if short == long || long.len() - short.len() > 1 {
        return false;
    }
    let same = short.iter().zip(long).take_while(|(x, y)| x == y).count();
    let skip = usize::from(short.len() == long.len());
    short.get(same + skip..) == long.get(same + 1..)
}

#[cfg(test)]
mod tests;
