//! How much two passages read like one another, by the words they share.

use core::cmp::Ordering;

use crate::compare::units::Unit;

/// Out of 100 words of both passages, how many must be shared for one to be a new wording of
/// the other at the same place.
const IN_PLACE: usize = 45;
/// The same at another place, where chance has more passages to choose from.
pub(super) const MOVED: usize = 70;
/// The same for a passage that was split or joined.
const SPLIT: usize = 60;

/// A passage that grew or shrank a lot is still the same one if this many of the 100 words of
/// the shorter are in the longer, and it has at least [`KEPT_WORDS`].
const KEPT: usize = 80;
const KEPT_WORDS: usize = 6;

/// How many words two passages at the same place share, 0 unless one reads as a new wording
/// of the other.
pub(super) fn reworded(a: &[u32], b: &[u32]) -> usize {
    let least = a.len().min(b.len());
    if least < KEPT_WORDS {
        return shared(a, b, IN_PLACE);
    }
    let count = common(a, b);
    let alike = count * 200 >= IN_PLACE * (a.len() + b.len());
    if alike || count * 100 >= KEPT * least {
        count
    } else {
        0
    }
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

/// How many words `whole` shares with `first` and `second` together, 0 unless it reads as
/// split into these two: most of each must come from it.
pub(super) fn split(whole: &Unit, first: &Unit, second: &Unit) -> usize {
    let mut both: Vec<u32> = first.words.iter().chain(&second.words).copied().collect();
    both.sort_unstable();
    let all = shared(&whole.words, &both, SPLIT);
    let brings = |half: &Unit, other: &Unit| {
        let without = common(&whole.words, &other.words);
        !half.words.is_empty() && all.saturating_sub(without) * 100 >= SPLIT * half.words.len()
    };
    if all > 0 && brings(first, second) && brings(second, first) {
        all
    } else {
        0
    }
}

/// Whether `half` can be the first part of `whole`: a quick look before [`split`].
pub(super) fn may_split(whole: &Unit, half: &Unit) -> bool {
    half.words.len() < whole.words.len()
        && common(&whole.words, &half.words) * 100 >= SPLIT * half.words.len()
}
