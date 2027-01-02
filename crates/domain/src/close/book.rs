//! Slips of known names in the manuscript: capitalised words close to a name, but not it.

use std::collections::BTreeSet;

mod words;

use self::words::{Seen, Words, capitalised};
use super::{Close, close, is_slip, letters};
use crate::names::{Found, is_stop};

/// Most times a slip that changes the sound may come back: more often, it is meant.
const RARE: usize = 3;
/// How many times more often than such a slip the name itself has to be there.
const USUAL: usize = 4;
/// Characters that end a sentence.
const ENDS: [char; 5] = ['.', '!', '?', '…', '\n'];

/// Fewest letters of a family name whose slips are known by the first name before it.
const FAMILY: usize = 3;

/// A spelling close to a name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slip {
    /// The word as written in the text.
    pub word: String,
    /// The word of the name it is close to.
    pub right: String,
    /// Which name holds `right`: an index into the names given.
    pub name: usize,
    /// How close they are.
    pub close: Close,
    /// It is rare next to the name, and never in one sentence with it: hardly another person.
    pub rare: bool,
    /// Where it stands, in reading order.
    pub found: Vec<Found>,
}

/// The word of a name that another one is close to.
struct Near<'a> {
    close: Close,
    name: usize,
    right: &'a str,
    /// The right first name stands before it: `Ambrose Tul` for `Ambrose Tull`.
    family: bool,
}

/// Every slip for one of `names` in `bodies`, by first place. `others` are words that are right.
///
/// A word of a name, one the text also writes without a capital, and one with a first or family
/// name that is not the page's are left out. One letter apart also has to be [`Slip::rare`], or
/// to follow the right first name.
pub fn find_slips(bodies: &[&str], names: &[String], others: &[String]) -> Vec<Slip> {
    let words: Vec<Vec<&str>> = names.iter().map(|name| parts(name)).collect();
    let seen = capitalised(bodies, &words);
    let right: BTreeSet<&str> = words
        .iter()
        .flatten()
        .copied()
        .chain(others.iter().map(String::as_str))
        .collect();
    let mut slips: Vec<Slip> = seen
        .iter()
        .filter(|(word, _)| !right.contains(*word))
        .filter_map(|(word, places)| slip(bodies, word, places, (&words, &seen)))
        .collect();
    let small = lowercase(bodies, &slips);
    slips.retain(|slip| !small.contains(&slip.word.to_lowercase()));
    slips.sort_by_key(|slip| slip.found.first().map(|found| (found.body, found.start)));
    slips
}

/// What `word`, seen at `places`, is a slip for.
fn slip(
    bodies: &[&str],
    word: &str,
    places: &[Seen<'_>],
    (words, seen): (&[Vec<&str>], &Words<'_>),
) -> Option<Slip> {
    let near = closest(word, places, words, seen)?;
    let own = words.get(near.name)?;
    let usual = seen.get(near.right).map_or(0, Vec::len);
    let rare = places.len() <= RARE
        && usual >= places.len() * USUAL
        && !places.iter().any(|it| beside(bodies, it.found, near.right));
    let letter = near.close == Close::Letter;
    let meant = places
        .iter()
        .any(|it| stranger(it.after, own) || letter && !near.family && stranger(it.before, own));
    (!meant && (!letter || rare || near.family)).then(|| Slip {
        word: word.to_owned(),
        right: near.right.to_owned(),
        name: near.name,
        close: near.close,
        rare,
        found: places.iter().map(|it| it.found).collect(),
    })
}

/// The closest word of a name to `word`; of two as close, the one seen most.
fn closest<'a>(
    word: &str,
    places: &[Seen<'_>],
    words: &[Vec<&'a str>],
    seen: &Words<'_>,
) -> Option<Near<'a>> {
    let times = |name: &str| seen.get(name).map_or(0, Vec::len);
    let mut found: Vec<Near<'a>> = Vec::new();
    for (name, parts) in words.iter().enumerate() {
        let family = match parts.as_slice() {
            [.., first, last] => places
                .iter()
                .any(|it| it.before == Some(*first))
                .then(|| close(word, last))
                .flatten()
                .filter(|_| letters(last).len() >= FAMILY)
                .map(|close| (close, *last)),
            _ => None,
        };
        let slips = parts
            .iter()
            .filter_map(|part| is_slip(word, part).map(|close| (close, *part)));
        found.extend(family.into_iter().chain(slips).map(|(close, right)| Near {
            close,
            name,
            right,
            family: family.is_some_and(|(_, last)| last == right),
        }));
    }
    found
        .into_iter()
        .min_by_key(|near| (near.close, core::cmp::Reverse(times(near.right))))
}

/// The capitalised words of a name that are not stop words.
fn parts(name: &str) -> Vec<&str> {
    name.split_whitespace()
        .filter(|word| word.chars().next().is_some_and(char::is_uppercase))
        .filter(|word| !is_stop(&word.to_lowercase()))
        .collect()
}

/// Whether a capitalised word beside a slip belongs to another name: `Marin Vale` is not
/// Maren Oyelaran.
fn stranger(beside: Option<&str>, own: &[&str]) -> bool {
    beside.is_some_and(|word| {
        !own.iter()
            .any(|part| *part == word || is_slip(word, part).is_some())
    })
}

/// Whether `name` stands in the sentence around `found`.
fn beside(bodies: &[&str], found: Found, name: &str) -> bool {
    let body = bodies.get(found.body).copied().unwrap_or_default();
    let before = body.get(..found.start).unwrap_or_default();
    let after = body.get(found.end..).unwrap_or_default();
    let before = before.rsplit(ENDS).next().unwrap_or_default();
    let after = after.split(ENDS).next().unwrap_or_default();
    before.contains(name) || after.contains(name)
}

/// The words of `slips` that the text also writes without a capital: common words.
fn lowercase(bodies: &[&str], slips: &[Slip]) -> BTreeSet<String> {
    let wanted: BTreeSet<String> = slips.iter().map(|it| it.word.to_lowercase()).collect();
    if wanted.is_empty() {
        return wanted;
    }
    bodies
        .iter()
        .flat_map(|body| body.split(|c: char| !c.is_alphanumeric()))
        .filter(|word| wanted.contains(*word))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
