//! How much two passages read like one another, by the words they share.

use core::cmp::Ordering;
use std::collections::BTreeSet;

use crate::compare::units::Unit;

/// Out of 100 words of both passages, how many must be shared for one to be a new wording of
/// the other at the same place.
const IN_PLACE: usize = 45;
/// The same at another place, where chance has more passages to choose from.
pub(super) const MOVED: usize = 70;
/// The same for a passage that was split or joined.
const SPLIT: usize = 60;
/// The most passages one is split into; more show as added.
const PARTS: usize = 8;

/// A passage that grew or shrank a lot is still the same one if this many of the 100 words of
/// the shorter are in the longer, it has at least [`KEPT_WORDS`], and most stand in a row.
const KEPT: usize = 80;
const KEPT_WORDS: usize = 6;

/// How many words two passages at the same place share, 0 unless one reads as a new wording
/// of the other.
pub(super) fn reworded(a: &Unit, b: &Unit) -> usize {
    let (left, right) = (a.words.len(), b.words.len());
    let least = left.min(right);
    if least < KEPT_WORDS {
        return shared(&a.words, &b.words, IN_PLACE);
    }
    let count = common(&a.words, &b.words);
    let alike = count * 200 >= IN_PLACE * (left + right);
    if alike || (count * 100 >= KEPT * least && in_a_row(a, b)) {
        count
    } else {
        0
    }
}

/// Whether most neighbouring words of the shorter passage are neighbours in the longer one.
/// Common words alone are all found in any long passage, but not in the same order.
fn in_a_row(a: &Unit, b: &Unit) -> bool {
    let (short, long) = if a.order.len() < b.order.len() {
        (&a.order, &b.order)
    } else {
        (&b.order, &a.order)
    };
    let twos: BTreeSet<&[u32]> = short.windows(2).collect();
    let kept: BTreeSet<&[u32]> = long.windows(2).filter(|two| twos.contains(two)).collect();
    kept.len() * 100 >= SPLIT * twos.len()
}

/// How many words two sorted lists share, 0 if fewer than `least` percent of all.
pub(super) fn shared(a: &[u32], b: &[u32], least: usize) -> usize {
    let enough = |count: usize| count * 200 >= least * (a.len() + b.len());
    if !enough(a.len().min(b.len())) {
        return 0;
    }
    let count = common(a, b);
    if enough(count) { count } else { 0 }
}

/// How many words two sorted lists share.
fn common(a: &[u32], b: &[u32]) -> usize {
    let (mut left, mut right) = (a, b);
    let mut count = 0;
    while let ([x, more_left @ ..], [y, more_right @ ..]) = (left, right) {
        match x.cmp(y) {
            Ordering::Less => left = more_left,
            Ordering::Greater => right = more_right,
            Ordering::Equal => {
                count += 1;
                (left, right) = (more_left, more_right);
            },
        }
    }
    count
}

/// Into how many of the passages `parts` the passage `whole` was split, and how many words it
/// shares with them: most words of each must come from it. `None` if it was not split.
pub(super) fn split(whole: &Unit, parts: &[Unit]) -> Option<(usize, usize)> {
    let mut left = whole.words.clone();
    let (mut number, mut kept, mut all) = (0, 0, 0);
    for part in parts.iter().take(PARTS) {
        let count = common(&left, &part.words);
        if part.words.is_empty() || count * 100 < SPLIT * part.words.len() {
            break;
        }
        left = without(&left, &part.words);
        number += 1;
        kept += count;
        all += part.words.len();
    }
    let alike = kept * 200 >= SPLIT * (whole.words.len() + all);
    (number > 1 && alike).then_some((number, kept))
}

/// The sorted list `a` less the words of the sorted list `b`, each as often as it is there.
fn without(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut gone = b.iter().peekable();
    a.iter()
        .filter(|word| {
            while gone.next_if(|it| it < word).is_some() {}
            gone.next_if(|it| it == word).is_none()
        })
        .copied()
        .collect()
}
