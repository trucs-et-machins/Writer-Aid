//! Finds what two sequences have in common, in order, within a fixed amount of work.

use core::cmp::Reverse;
use core::ops::Range;
use std::collections::BTreeMap;

/// The largest table filled for one stretch, in cells: 2,000 words against 2,000.
const TABLE: usize = 4_000_000;
/// All the work of one comparison, in cells.
const WORK: usize = 16_000_000;

/// The work left for one comparison. Once it is used up, what is still open counts as changed.
#[derive(Debug)]
pub(super) struct Budget(usize);

impl Default for Budget {
    fn default() -> Self {
        Self(WORK)
    }
}

impl Budget {
    #[cfg(test)]
    pub(super) const fn of(work: usize) -> Self {
        Self(work)
    }

    /// Takes `cost` from what is left; false if there is not enough.
    const fn spend(&mut self, cost: usize) -> bool {
        match self.0.checked_sub(cost) {
            Some(left) => {
                self.0 = left;
                true
            },
            None => false,
        }
    }
}

/// Two stretches still to compare.
type Gap = (Range<usize>, Range<usize>);

/// The positions where `a` and `b` agree, rising in both: the longest such list for texts of
/// ordinary length, a good one for the others.
pub(super) fn align(a: &[u32], b: &[u32], budget: &mut Budget) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut open: Vec<Gap> = vec![(0..a.len(), 0..b.len())];
    while let Some(gap) = open.pop() {
        let (left, right) = trim(a, b, gap, &mut found);
        if left.is_empty() || right.is_empty() {
            continue;
        }
        let (Some(from), Some(to)) = (a.get(left.clone()), b.get(right.clone())) else {
            continue;
        };
        let cells = from.len().saturating_mul(to.len());
        if cells <= TABLE && budget.spend(cells) {
            let pairs = longest(from, to).into_iter();
            found.extend(pairs.map(|(i, j)| (left.start + i, right.start + j)));
        } else if budget.spend(from.len() + to.len()) {
            split(&anchors(from, to), (left, right), &mut found, &mut open);
        }
    }
    found.sort_unstable();
    found
}

/// Takes the equal start and end off a gap, noting them.
fn trim(a: &[u32], b: &[u32], gap: Gap, found: &mut Vec<(usize, usize)>) -> Gap {
    let (mut left, mut right) = gap;
    let same = |i: usize, j: usize| a.get(i).is_some_and(|it| b.get(j) == Some(it));
    while !left.is_empty() && !right.is_empty() && same(left.start, right.start) {
        found.push((left.start, right.start));
        left.start += 1;
        right.start += 1;
    }
    while !left.is_empty() && !right.is_empty() && same(left.end - 1, right.end - 1) {
        left.end -= 1;
        right.end -= 1;
        found.push((left.end, right.end));
    }
    (left, right)
}

/// Notes the anchors of a gap and leaves what lies between them open.
fn split(
    anchors: &[(usize, usize)],
    gap: Gap,
    found: &mut Vec<(usize, usize)>,
    open: &mut Vec<Gap>,
) {
    let (left, right) = gap;
    if anchors.is_empty() {
        return;
    }
    let (mut i, mut j) = (left.start, right.start);
    for (x, y) in anchors {
        let (x, y) = (left.start + x, right.start + y);
        found.push((x, y));
        open.push((i..x, j..y));
        (i, j) = (x + 1, y + 1);
    }
    open.push((i..left.end, j..right.end));
}

/// What stands exactly once in each of the two, as the longest list rising in both.
fn anchors(a: &[u32], b: &[u32]) -> Vec<(usize, usize)> {
    let mut seen: BTreeMap<u32, (Once, Once)> = BTreeMap::new();
    for (i, value) in a.iter().enumerate() {
        seen.entry(*value).or_default().0.see(i);
    }
    for (j, value) in b.iter().enumerate() {
        seen.entry(*value).or_default().1.see(j);
    }
    let mut both: Vec<(usize, usize)> = seen
        .into_values()
        .filter_map(|(left, right)| left.at().zip(right.at()))
        .collect();
    both.sort_unstable();
    rising(&both)
}

/// Whether something was seen never, once (and where), or more often.
#[derive(Clone, Copy, Debug, Default)]
enum Once {
    #[default]
    Never,
    At(usize),
    Often,
}

impl Once {
    const fn see(&mut self, at: usize) {
        *self = match self {
            Self::Never => Self::At(at),
            Self::At(_) | Self::Often => Self::Often,
        };
    }

    const fn at(self) -> Option<usize> {
        match self {
            Self::At(at) => Some(at),
            Self::Never | Self::Often => None,
        }
    }
}

/// The longest part of `pairs` (sorted, no position twice) whose second position rises too.
fn rising(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut tops: Vec<(usize, usize)> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(pairs.len());
    for (index, (_, j)) in pairs.iter().enumerate() {
        let place = tops.partition_point(|(top, _)| top < j);
        before.push(
            place
                .checked_sub(1)
                .and_then(|below| tops.get(below))
                .map(|top| top.1),
        );
        match tops.get_mut(place) {
            Some(top) => *top = (*j, index),
            None => tops.push((*j, index)),
        }
    }
    let mut chain = Vec::new();
    let mut next = tops.last().map(|top| top.1);
    while let Some(index) = next {
        chain.extend(pairs.get(index).copied());
        next = before.get(index).copied().flatten();
    }
    chain.sort_unstable_by_key(|pair| Reverse(*pair));
    chain.reverse();
    chain
}

/// The longest common list of two short stretches, by the textbook table. A stretch pair fits
/// [`TABLE`], so the shorter one has at most 2,000 items and every count fits.
fn longest(a: &[u32], b: &[u32]) -> Vec<(usize, usize)> {
    let width = b.len() + 1;
    let mut table = vec![0_u16; width * (a.len() + 1)];
    for (i, value) in a.iter().enumerate().rev() {
        let (above, below) = table.split_at_mut(width * (i + 1));
        let row = above.iter_mut().rev().skip(1);
        let next = below.get(..width).unwrap_or_default().iter().rev().skip(1);
        let (mut right, mut corner) = (0_u16, 0_u16);
        for ((cell, down), other) in row.zip(next).zip(b.iter().rev()) {
            *cell = if value == other {
                corner.saturating_add(1)
            } else {
                right.max(*down)
            };
            (right, corner) = (*cell, *down);
        }
    }
    let count = |i: usize, j: usize| table.get(i * width + j).copied().unwrap_or(0);
    let (mut i, mut j) = (0, 0);
    let mut found = Vec::new();
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        if x == y {
            found.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if count(i + 1, j) >= count(i, j + 1) {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

#[cfg(test)]
#[path = "align_tests.rs"]
mod tests;
