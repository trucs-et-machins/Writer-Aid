//! Pairs the passages of one stretch by the words they share, keeping their order.

use super::Pair;
use super::likeness::{reworded, split};
use crate::compare::units::Unit;

/// What one table cell costs, in words looked at.
const CELL: usize = 8;

/// The words looked at to compare every passage of `left` with every one of `right`.
pub(super) fn cost(old: &[Unit], new: &[Unit], left: &[usize], right: &[usize]) -> usize {
    let words = |units: &[Unit], list: &[usize]| -> usize {
        let counts = list.iter().filter_map(|at| units.get(*at));
        counts.map(|unit| unit.words.len()).sum()
    };
    let cells = left.len().saturating_mul(right.len()).saturating_mul(CELL);
    words(old, left)
        .saturating_mul(right.len())
        .saturating_add(words(new, right).saturating_mul(left.len()))
        .saturating_add(cells)
}

/// What to do with the first passages of what is left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Step {
    /// The older one has no partner.
    #[default]
    SkipOld,
    /// The newer one has none.
    SkipNew,
    /// They are a pair of this many older and newer passages.
    Take(usize, usize),
}

/// The pairs of one stretch, cut in half `halvings` times first to bound the work.
pub(super) fn pairs(
    old: &[Unit],
    new: &[Unit],
    (left, right): (&[usize], &[usize]),
    halvings: u32,
) -> Vec<Pair> {
    if left.is_empty() || right.is_empty() {
        return Vec::new();
    }
    if let Some(fewer) = halvings.checked_sub(1) {
        let (left, left_rest) = left.split_at(left.len() / 2);
        let (right, right_rest) = right.split_at(right.len() / 2);
        let mut found = pairs(old, new, (left, right), fewer);
        found.extend(pairs(old, new, (left_rest, right_rest), fewer));
        return found;
    }
    let table = Table::filled(&row(old, left), &row(new, right));
    let (mut i, mut j) = (0, 0);
    let mut found = Vec::new();
    while let (Some(x), Some(y)) = (left.get(i), right.get(j)) {
        match table.at(i, j).1 {
            Step::SkipOld => i += 1,
            Step::SkipNew => j += 1,
            Step::Take(a, b) => {
                found.push(Pair {
                    old: *x..*x + a,
                    new: *y..*y + b,
                    moved: false,
                });
                (i, j) = (i + a, j + b);
            },
        }
    }
    found
}

/// A passage without a partner, first in the row of those that follow one another.
type Place<'a> = &'a [Unit];

fn row<'a>(units: &'a [Unit], list: &[usize]) -> Vec<Place<'a>> {
    let mut places = Vec::with_capacity(list.len());
    let (mut end, mut above) = (0, None);
    for at in list.iter().rev() {
        if above != Some(at + 1) {
            end = at + 1;
        }
        above = Some(*at);
        places.push(units.get(*at..end).unwrap_or_default());
    }
    places.reverse();
    places
}

/// For every pair of starting points, the words kept together from there on and the step that
/// keeps most.
struct Table {
    width: usize,
    cells: Vec<(usize, Step)>,
}

impl Table {
    fn filled(left: &[Place<'_>], right: &[Place<'_>]) -> Self {
        let width = right.len() + 1;
        let mut table = Self {
            width,
            cells: vec![(0, Step::default()); width * (left.len() + 1)],
        };
        for (i, from) in left.iter().enumerate().rev() {
            for (j, to) in right.iter().enumerate().rev() {
                let best = table.best((i, j), from, to);
                if let Some(cell) = table.cells.get_mut(i * width + j) {
                    *cell = best;
                }
            }
        }
        table
    }

    fn at(&self, i: usize, j: usize) -> (usize, Step) {
        let cell = self.cells.get(i * self.width + j);
        cell.copied().unwrap_or_default()
    }

    fn best(&self, (i, j): (usize, usize), from: Place<'_>, to: Place<'_>) -> (usize, Step) {
        let mut best = (self.at(i + 1, j).0, Step::SkipOld);
        let skip = self.at(i, j + 1).0;
        if skip > best.0 {
            best = (skip, Step::SkipNew);
        }
        let ([one, ..], [other, ..]) = (from, to) else {
            return best;
        };
        let cut = split(one, to).map(|(parts, words)| (words, 1, parts));
        let joined = split(other, from).map(|(parts, words)| (words, parts, 1));
        let pair = (reworded(one, other), 1, 1);
        for (words, a, b) in [Some(pair), cut, joined].into_iter().flatten() {
            let all = words + self.at(i + a, j + b).0;
            if words > 0 && all >= best.0 {
                best = (all, Step::Take(a, b));
            }
        }
        best
    }
}
