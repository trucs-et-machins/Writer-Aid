//! What the writer can count on, for every shape of graph: each page on a spot of its own,
//! everything in the frame, linked pages near each other, separate groups apart.

use super::{Point, SPACING, layout, repel};
use crate::calls::graph::MAX_DOTS;

/// How wide a dot is drawn, in layout units at the natural zoom.
const DOT: f64 = 14.0;
/// How far from the middle the smallest phone still shows, zoomed out all the way.
const FRAME: f64 = 4_000.0;

/// A graph to lay out.
struct Shape {
    name: &'static str,
    count: usize,
    lines: Vec<(usize, usize)>,
    pinned: bool,
}

impl Shape {
    fn new(name: &'static str, count: usize, lines: Vec<(usize, usize)>) -> Self {
        let pinned = false;
        Self {
            name,
            count,
            lines,
            pinned,
        }
    }

    fn pinned(self) -> Self {
        Self {
            pinned: true,
            ..self
        }
    }

    fn points(&self) -> Vec<Point> {
        layout(self.count, &self.lines, self.pinned)
    }

    fn linked(&self, a: usize, b: usize) -> bool {
        self.lines.contains(&(a, b)) || self.lines.contains(&(b, a))
    }
}

fn chain(count: usize) -> Vec<(usize, usize)> {
    (1..count).map(|n| (n - 1, n)).collect()
}

fn star(count: usize) -> Vec<(usize, usize)> {
    (1..count).map(|n| (0, n)).collect()
}

/// Each page linked to the ones `steps` further, all the way round.
fn ring(first: usize, count: usize, steps: &[usize]) -> Vec<(usize, usize)> {
    (0..count)
        .flat_map(|n| {
            steps
                .iter()
                .map(move |step| (first + n, first + (n + step) % count))
        })
        .collect()
}

/// Two groups of six pages without a line between them.
fn two_groups() -> Shape {
    let lines = [ring(0, 6, &[1, 2]), ring(6, 6, &[1, 2])].concat();
    Shape::new("two groups", 12, lines)
}

/// Small graphs in which every page has a line.
fn small() -> Vec<Shape> {
    vec![
        Shape::new("a pair", 2, chain(2)).pinned(),
        Shape::new("a chain", 12, chain(12)),
        Shape::new("a star", 13, star(13)).pinned(),
        two_groups(),
    ]
}

/// Every shape, up to the most pages one graph shows.
fn all() -> Vec<Shape> {
    let mut shapes = small();
    shapes.extend([
        Shape::new("one page", 1, Vec::new()),
        Shape::new("one page in the middle", 1, Vec::new()).pinned(),
        Shape::new("two pages without links", 2, Vec::new()),
        Shape::new("no links", 12, Vec::new()),
        Shape::new("most pages, no links", MAX_DOTS, Vec::new()),
        Shape::new("most pages, a chain", MAX_DOTS, chain(MAX_DOTS)),
        Shape::new("most pages, a star", MAX_DOTS, star(MAX_DOTS)).pinned(),
        Shape::new(
            "most pages, a web",
            MAX_DOTS,
            ring(0, MAX_DOTS, &[1, 7, 31]),
        ),
    ]);
    shapes
}

fn gap(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Every two pages once: whether a line joins them, and how far apart they are.
fn gaps(shape: &Shape) -> Vec<(bool, f64)> {
    let points = shape.points();
    let pairs = (0..shape.count).flat_map(|b| (0..b).map(move |a| (a, b)));
    pairs
        .map(|(a, b)| (shape.linked(a, b), gap(points[a], points[b])))
        .collect()
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), v| (sum + v, count + 1.0));
    sum / count
}

#[test]
fn every_page_has_a_place_inside_the_frame() {
    for shape in all() {
        let (name, points) = (shape.name, shape.points());
        assert_eq!(points.len(), shape.count, "{name}: a place for each page");
        for point in points {
            let inside = point.x.abs() < FRAME && point.y.abs() < FRAME;
            assert!(inside, "{name}: {point:?}");
        }
    }
}

#[test]
fn no_two_pages_cover_each_other() {
    for shape in all() {
        for (_, gap) in gaps(&shape) {
            assert!(gap > DOT, "{}: two pages {gap} apart", shape.name);
        }
    }
}

#[test]
fn a_line_is_about_as_long_as_promised() {
    for shape in small() {
        for (_, gap) in gaps(&shape).into_iter().filter(|(linked, _)| *linked) {
            let about = (SPACING / 2.0..SPACING * 2.0).contains(&gap);
            assert!(about, "{}: a line {gap} long", shape.name);
        }
    }
}

#[test]
fn linked_pages_are_nearer_than_unlinked_ones() {
    for shape in all().iter().filter(|shape| !shape.lines.is_empty()) {
        let found = gaps(shape);
        if found.iter().all(|(linked, _)| *linked) {
            continue;
        }
        let of = |wanted: bool| {
            let some = found.iter().filter(move |(linked, _)| *linked == wanted);
            mean(some.map(|(_, gap)| *gap))
        };
        let (near, far) = (of(true), of(false));
        assert!(near < far, "{}: linked {near}, not {far}", shape.name);
    }
}

#[test]
fn separate_groups_keep_apart() {
    let points = two_groups().points();
    let middle = |group: &[Point]| Point {
        x: mean(group.iter().map(|p| p.x)),
        y: mean(group.iter().map(|p| p.y)),
    };
    let (one, two) = points.split_at(6);
    for (group, other) in [(one, two), (two, one)] {
        for point in group {
            let (own, strange) = (gap(*point, middle(group)), gap(*point, middle(other)));
            assert!(own < strange, "{point:?}: own {own}, other {strange}");
        }
    }
}

#[test]
fn pages_on_the_same_spot_are_pushed_apart() {
    let spot = Point { x: 30.0, y: -20.0 };
    let mut push = [Point::default(); 2];
    repel(&[spot, spot], &mut push);
    let [a, b] = push;
    let against = a.x.mul_add(b.x, a.y * b.y);
    assert!(against < 0.0, "opposite ways: {a:?} and {b:?}");
}
