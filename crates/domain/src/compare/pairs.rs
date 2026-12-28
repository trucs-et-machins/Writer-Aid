//! Decides which passage of the older text became which passage of the newer one.

use core::cmp::Reverse;
use core::ops::Range;
use std::collections::{BTreeMap, BTreeSet};

use super::align::{Budget, align};
use super::units::Unit;

mod gap;
mod likeness;

/// The most words looked at while pairing reworded passages, over the whole text.
const WORK: usize = 8_000_000;
/// Words a passage needs to be told from others by itself.
const TELLING: usize = 3;
/// Words a passage needs to be recognised after it moved **and** changed.
const MOVED_WORDS: usize = 8;

/// Passages of the two texts that belong together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pair {
    /// One passage of the older text, or two that were joined.
    pub(super) old: Range<usize>,
    /// One passage of the newer text, or two made of one.
    pub(super) new: Range<usize>,
    /// It stands at another place now.
    pub(super) moved: bool,
}

impl Pair {
    const fn one(old: usize, new: usize, moved: bool) -> Self {
        Self {
            old: old..old + 1,
            new: new..new + 1,
            moved,
        }
    }
}

/// Every pair: those that kept their place, by place, then the moved ones.
///
/// Passages with a few words are placed first. Lines of a word or two and then scene breaks
/// stand anywhere, so they only fill what is left between the others, and never move.
pub(super) fn pairs(old: &[Unit], new: &[Unit], budget: &mut Budget) -> Vec<Pair> {
    let mut open = Open::with(old, new, TELLING, &[]);
    let mut kept = same_in_place(old, new, &[], &open, budget);
    open.close(&kept);
    let mut moved = same_words_elsewhere(old, new, &open);
    let mut used = kept.clone();
    used.extend(moved.iter().cloned());
    for least in [1, 0] {
        open = Open::with(old, new, least, &used);
        let found = if least == 0 {
            same_in_place(old, new, &kept, &open, budget)
        } else {
            reworded_in_place(old, new, &kept, &open)
        };
        open.close(&found);
        used.extend(found.iter().cloned());
        settle(&mut kept, found);
    }
    moved.extend(reworded_elsewhere(old, new, &open));
    kept.extend(moved);
    kept
}

/// Adds pairs that stand between those `kept`.
fn settle(kept: &mut Vec<Pair>, more: Vec<Pair>) {
    kept.extend(more);
    kept.sort_by_key(|pair| pair.old.start);
}

/// The open passages between each two of the pairs `kept`, where both texts have some.
fn gaps(old: &[Unit], new: &[Unit], kept: &[Pair], open: &Open) -> Vec<(Vec<usize>, Vec<usize>)> {
    let end = (old.len()..old.len(), new.len()..new.len());
    let stops = kept.iter().map(|pair| (pair.old.clone(), pair.new.clone()));
    let mut found = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (x, y) in stops.chain([end]) {
        let left: Vec<usize> = open.old.range(i..x.start).copied().collect();
        let right: Vec<usize> = open.new.range(j..y.start).copied().collect();
        if !left.is_empty() && !right.is_empty() {
            found.push((left, right));
        }
        (i, j) = (x.end, y.end);
    }
    found
}

/// The open passages that read the same and stand in the same order between those `kept`.
fn same_in_place(
    old: &[Unit],
    new: &[Unit],
    kept: &[Pair],
    open: &Open,
    budget: &mut Budget,
) -> Vec<Pair> {
    let names = |units: &[Unit], list: &[usize]| -> Vec<u32> {
        let named = list.iter().filter_map(|at| units.get(*at));
        named.map(|unit| unit.name).collect()
    };
    let mut found = Vec::new();
    for (left, right) in gaps(old, new, kept, open) {
        for (i, j) in align(&names(old, &left), &names(new, &right), budget) {
            if let (Some(from), Some(to)) = (left.get(i), right.get(j)) {
                found.push(Pair::one(*from, *to, false));
            }
        }
    }
    found
}

/// The passages without a partner yet.
struct Open {
    old: BTreeSet<usize>,
    new: BTreeSet<usize>,
}

impl Open {
    /// The passages of at least `least` words that are in none of the pairs `used`.
    fn with(old: &[Unit], new: &[Unit], least: usize, used: &[Pair]) -> Self {
        let of = |units: &[Unit]| -> BTreeSet<usize> {
            let all = units.iter().enumerate();
            all.filter(|(_, unit)| unit.words.len() >= least)
                .map(|(at, _)| at)
                .collect()
        };
        let mut open = Self {
            old: of(old),
            new: of(new),
        };
        open.close(used);
        open
    }

    fn close(&mut self, pairs: &[Pair]) {
        for pair in pairs {
            for at in pair.old.clone() {
                self.old.remove(&at);
            }
            for at in pair.new.clone() {
                self.new.remove(&at);
            }
        }
    }
}

/// Passages that read the same at another place.
fn same_words_elsewhere(old: &[Unit], new: &[Unit], open: &Open) -> Vec<Pair> {
    let mut places: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for at in open.old.iter().rev() {
        if let Some(unit) = old.get(*at) {
            places.entry(unit.name).or_default().push(*at);
        }
    }
    open.new
        .iter()
        .filter_map(|at| {
            let from = places.get_mut(&new.get(*at)?.name)?.pop()?;
            Some(Pair::one(from, *at, true))
        })
        .collect()
}

/// Between two passages that stayed, the ones that are a new wording of each other.
fn reworded_in_place(old: &[Unit], new: &[Unit], kept: &[Pair], open: &Open) -> Vec<Pair> {
    let gaps = gaps(old, new, kept, open);
    let cost: usize = gaps
        .iter()
        .map(|(left, right)| gap::cost(old, new, left, right))
        .sum();
    let mut halvings = 0;
    while cost >> halvings > WORK {
        halvings += 1;
    }
    gaps.iter()
        .flat_map(|(left, right)| gap::pairs(old, new, (left, right), halvings))
        .collect()
}

/// Passages that moved and changed a little on the way. Left out when there is too much to
/// look at: they show as removed and added.
fn reworded_elsewhere(old: &[Unit], new: &[Unit], open: &Open) -> Vec<Pair> {
    let long = |units: &[Unit], single: &BTreeSet<usize>| -> Vec<usize> {
        let words = |at: &usize| units.get(*at).map_or(0, |unit| unit.words.len());
        let found = single.iter().copied();
        found.filter(|at| words(at) >= MOVED_WORDS).collect()
    };
    let (left, right) = (long(old, &open.old), long(new, &open.new));
    if gap::cost(old, new, &left, &right) > WORK {
        return Vec::new();
    }
    let mut likely: Vec<(usize, usize, usize)> = Vec::new();
    for i in &left {
        for j in &right {
            let (Some(from), Some(to)) = (old.get(*i), new.get(*j)) else {
                continue;
            };
            let shared = likeness::shared(&from.words, &to.words, likeness::MOVED);
            let all = from.words.len() + to.words.len();
            if shared > 0 {
                likely.push((shared * 2_000 / all, *i, *j));
            }
        }
    }
    likely.sort_unstable_by_key(|(likeness, i, j)| (Reverse(*likeness), *i, *j));
    let (mut from, mut to) = (BTreeSet::new(), BTreeSet::new());
    likely.retain(|(_, i, j)| {
        let free = !from.contains(i) && !to.contains(j);
        free && from.insert(*i) && to.insert(*j)
    });
    likely
        .into_iter()
        .map(|(_, i, j)| Pair::one(i, j, true))
        .collect()
}
