//! A small force layout: dots push their near neighbours away, lines pull their ends
//! together, a light pull keeps everything near the origin. Deterministic, bounded work.
//!
//! Pushing is checked only between dots in the same or touching bins of a grid as wide as
//! the push reaches, so one round costs about as much as the dots and lines it has.

use std::collections::BTreeMap;

/// The length a line settles at, in layout units.
pub(crate) const SPACING: f64 = 100.0;
/// Rounds of moves; the step shrinks each round.
const ROUNDS: u32 = 160;
/// Beyond this distance dots no longer push each other.
const REACH: f64 = SPACING * 2.5;
/// Pull towards the origin, per unit of distance.
const GRAVITY: f64 = 0.06;
/// Dots without lines are pulled in this many times harder, so they gather close by.
const LONELY: f64 = 3.0;
/// The golden angle, spreading the first positions on a sunflower spiral.
const GOLDEN: f64 = 2.399_963_229_728_653;
/// Seed of the tiny generator that breaks ties between dots that start in line.
const SEED: u64 = 0x5EED_6A7A_F00D_CAFE;

/// A position.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Point {
    /// Horizontal.
    pub(crate) x: f64,
    /// Vertical.
    pub(crate) y: f64,
}

/// Positions for `count` dots joined by `edges` (index pairs); with `pinned`, the first
/// dot stays at the origin. Dots given first start nearer the middle.
pub(crate) fn layout(count: usize, edges: &[(usize, usize)], pinned: bool) -> Vec<Point> {
    let mut points = spiral(count);
    let mut push = vec![Point::default(); count];
    let mut pull = vec![GRAVITY * LONELY; count];
    for (from, to) in edges {
        for end in [from, to] {
            if let Some(slot) = pull.get_mut(*end) {
                *slot = GRAVITY;
            }
        }
    }
    for round in 0..ROUNDS {
        push.fill(Point::default());
        repel(&points, &mut push);
        attract(&points, edges, &mut push);
        let step = (SPACING * 1.5).mul_add(f64::from(ROUNDS - round) / f64::from(ROUNDS), 1.0);
        for (at, ((point, force), gravity)) in points.iter_mut().zip(&push).zip(&pull).enumerate() {
            if pinned && at == 0 {
                continue;
            }
            let total = Point {
                x: point.x.mul_add(-gravity, force.x),
                y: point.y.mul_add(-gravity, force.y),
            };
            let length = total.x.hypot(total.y);
            if length > 0.0 {
                let moved = length.min(step) / length;
                point.x = total.x.mul_add(moved, point.x);
                point.y = total.y.mul_add(moved, point.y);
            }
        }
    }
    points
}

/// Starting positions on a sunflower spiral, nudged by a seeded generator.
fn spiral(count: usize) -> Vec<Point> {
    let mut state = SEED;
    (0..count)
        .map(|at| {
            let n = f64::from(u32::try_from(at).unwrap_or(u32::MAX));
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let jitter =
                f64::from(u32::try_from(state >> 40).unwrap_or(0)) / f64::from(1_u32 << 24);
            let radius = SPACING * 0.8 * n.sqrt();
            let angle = n.mul_add(GOLDEN, jitter * 0.3);
            Point {
                x: radius * angle.cos(),
                y: radius * angle.sin(),
            }
        })
        .collect()
}

/// Adds the push between every two dots closer than `REACH`.
fn repel(points: &[Point], push: &mut [Point]) {
    let columns = bins(points.iter().map(|p| p.x));
    let rows = bins(points.iter().map(|p| p.y));
    let mut grid: BTreeMap<(u32, u32), Vec<usize>> = BTreeMap::new();
    for (at, cell) in columns.iter().zip(&rows).enumerate() {
        grid.entry((*cell.0, *cell.1)).or_default().push(at);
    }
    for (at, ((point, force), cell)) in points
        .iter()
        .zip(push.iter_mut())
        .zip(columns.iter().zip(&rows))
        .enumerate()
    {
        let cells =
            around(*cell.0).flat_map(|column| around(*cell.1).map(move |row| (column, row)));
        let others = cells.filter_map(|key| grid.get(&key)).flatten();
        for other in others.filter(|other| **other != at) {
            if let Some(them) = points.get(*other) {
                add_push(point, them, at, *other, force);
            }
        }
    }
}

/// The push `them` gives `point`: strong up close, none beyond `REACH`.
fn add_push(point: &Point, them: &Point, at: usize, other: usize, force: &mut Point) {
    let (mut dx, mut dy) = (point.x - them.x, point.y - them.y);
    let mut distance = dx.hypot(dy);
    if distance < 0.01 {
        let sign = if at < other { 1.0 } else { -1.0 };
        (dx, dy, distance) = (sign * 0.01, 0.0, 0.01);
    }
    if distance < REACH {
        let strength = SPACING * SPACING / (distance * distance);
        force.x = dx.mul_add(strength, force.x);
        force.y = dy.mul_add(strength, force.y);
    }
}

/// Pulls the two ends of every line together, more the longer it is.
fn attract(points: &[Point], edges: &[(usize, usize)], push: &mut [Point]) {
    for (from, to) in edges {
        let (Some(a), Some(b)) = (points.get(*from), points.get(*to)) else {
            continue;
        };
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let distance = dx.hypot(dy);
        let strength = distance / SPACING;
        let pull = Point {
            x: dx * strength,
            y: dy * strength,
        };
        if let Some(force) = push.get_mut(*from) {
            force.x += pull.x;
            force.y += pull.y;
        }
        if let Some(force) = push.get_mut(*to) {
            force.x -= pull.x;
            force.y -= pull.y;
        }
    }
}

/// The bin of each value: sorted values open a new bin once past `REACH` from the bin's
/// first value, so two values closer than `REACH` are in the same or touching bins.
fn bins(values: impl Iterator<Item = f64>) -> Vec<u32> {
    let mut sorted: Vec<(f64, usize)> = values.enumerate().map(|(at, v)| (v, at)).collect();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut found = vec![0; sorted.len()];
    let (mut bin, mut start) = (0_u32, f64::NEG_INFINITY);
    for (value, at) in sorted {
        if value > start + REACH {
            bin = bin.saturating_add(1);
            start = value;
        }
        if let Some(slot) = found.get_mut(at) {
            *slot = bin;
        }
    }
    found
}

/// A bin and the two beside it.
fn around(bin: u32) -> impl Iterator<Item = u32> {
    bin.saturating_sub(1)..=bin.saturating_add(1)
}

#[cfg(test)]
mod promises;

#[cfg(test)]
mod tests {
    use super::{Point, SPACING, layout};

    fn gap(a: Point, b: Point) -> f64 {
        (a.x - b.x).hypot(a.y - b.y)
    }

    #[test]
    fn the_same_graph_lands_in_the_same_place() {
        let edges = [(0, 1), (1, 2), (2, 0), (3, 4)];
        assert_eq!(
            layout(6, &edges, false),
            layout(6, &edges, false),
            "deterministic"
        );
    }

    #[test]
    fn linked_dots_sit_closer_than_strangers() {
        let edges = [(0, 1), (2, 3)];
        let points = layout(4, &edges, true);
        let near = gap(points[0], points[1]);
        let far = gap(points[0], points[3]);
        assert!(near < far, "linked {near} vs unlinked {far}");
        assert!(near > SPACING * 0.3, "not on top of each other: {near}");
    }

    #[test]
    fn the_pinned_centre_stays_at_the_origin() {
        let points = layout(5, &[(0, 1), (0, 2), (0, 3), (0, 4)], true);
        assert_eq!(points[0], Point::default(), "centre");
        assert!(
            points.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
            "finite"
        );
    }

    #[test]
    fn nothing_and_one_dot_are_fine() {
        assert!(layout(0, &[], true).is_empty(), "empty");
        assert_eq!(
            layout(1, &[(0, 5)], true).len(),
            1,
            "a line to nowhere is skipped"
        );
    }
}
