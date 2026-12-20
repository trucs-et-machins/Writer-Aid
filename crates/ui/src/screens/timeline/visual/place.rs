//! Where things go on the field.
//!
//! Lanes one after another across the stage, and in view only the blocks, gaps and markers on screen, each with its box. "Along" is story time (left to right, or
//! top to bottom on a phone); "across" runs over the lanes. Pure.

use super::axis::Span;
use super::model::{Model, ROWS};

/// Thickness of one row of blocks in the "All scenes" lane on a wide window, in pixels.
pub const ROW: f64 = 26.0;
/// Room inside a lane around its blocks.
const PAD: f64 = 6.0;
/// Thickness of a character lane on a wide window.
pub const LANE: f64 = 40.0;
/// Shortest a block is drawn, so a minute still shows.
const SHORTEST: f64 = 6.0;
/// Size of a marker.
const MARK: f64 = 12.0;

/// A lane: "All scenes" (`None`) or one character's (an index into `Model::people`).
pub type LaneKey = Option<usize>;

/// Lane thicknesses: on a phone each lane is a column of the width given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// The "All scenes" lane.
    pub all: f64,
    /// A character lane.
    pub person: f64,
    /// A phone: rows in the first lane step in rather than stack.
    pub compact: bool,
}

impl Metrics {
    /// Wide windows: rows stacked in the first lane, thinner character lanes.
    pub const WIDE: Self = Self {
        all: PAD.mul_add(2.0, ROW * 3.0) + 4.0,
        person: LANE,
        compact: false,
    };

    /// A phone `width` pixels across its lanes, with `lanes` of them.
    pub fn columns(width: f64, lanes: usize) -> Self {
        let each = width / f64::from(u32::try_from(lanes.max(1)).unwrap_or(1));
        Self {
            all: each,
            person: each,
            compact: true,
        }
    }
}

/// What is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    /// Block `block` in a lane.
    Block(LaneKey, usize),
    /// The line between two blocks of a character, in their lane.
    Gap(usize, usize, usize),
    /// A marker.
    Mark(usize),
}

/// A box on the stage: from `along` for `length`, from `across` for `thick`, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Start along time.
    pub along: f64,
    /// Length along time.
    pub length: f64,
    /// Start across the lanes.
    pub across: f64,
    /// Thickness across.
    pub thick: f64,
}

/// The lanes shown, in order, with where each starts across the stage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lanes {
    /// Each lane and its start.
    pub tops: Vec<(LaneKey, f64)>,
    /// Their thicknesses.
    pub metrics: Option<Metrics>,
    /// All of them together.
    pub total: f64,
}

impl Lanes {
    /// "All scenes", then the characters of `people`, in that order.
    pub fn new(people: &[usize], metrics: Metrics) -> Self {
        let mut tops = vec![(None, 0.0)];
        let mut total = metrics.all;
        for &person in people {
            tops.push((Some(person), total));
            total += metrics.person;
        }
        Self {
            tops,
            metrics: Some(metrics),
            total,
        }
    }

    /// Where lane `key` starts and how thick it is.
    pub fn lane(&self, key: LaneKey) -> Option<(f64, f64)> {
        let metrics = self.metrics?;
        let (_, top) = self.tops.iter().find(|(k, _)| *k == key)?;
        Some((
            *top,
            if key.is_none() {
                metrics.all
            } else {
                metrics.person
            },
        ))
    }

    /// The box of `item`, with `scroll` pixels of lanes scrolled away.
    pub fn rect(&self, model: &Model, item: Item, span: Span, scroll: f64) -> Option<Rect> {
        let key = match item {
            Item::Block(key, _) => key,
            Item::Gap(person, ..) => Some(person),
            Item::Mark(n) => Some(model.markers.get(n)?.person),
        };
        let (top, thick) = self.lane(key)?;
        let top = top - scroll;
        let middle = top + thick / 2.0;
        let line = |along: f64, length: f64, size: f64| Rect {
            along,
            length,
            across: middle - size / 2.0,
            thick: size,
        };
        Some(match item {
            Item::Block(_, n) => {
                let b = model.blocks.get(n)?;
                let along = span.px(b.start);
                let length = (span.px(b.end) - along).max(SHORTEST);
                let band = match (key, self.metrics?.compact) {
                    (Some(_), _) => Band::One,
                    (None, false) => Band::Stacked,
                    (None, true) => Band::Stepped,
                };
                let (across, thick) = band.place(b.row, top, thick);
                Rect {
                    along,
                    length,
                    across,
                    thick,
                }
            },
            Item::Gap(_, from, to) => {
                let along = span.px(model.blocks.get(from)?.end);
                line(along, span.px(model.blocks.get(to)?.start) - along, 2.0)
            },
            Item::Mark(n) => line(span.px(model.markers.get(n)?.at) - MARK / 2.0, MARK, MARK),
        })
    }
}

/// How blocks sit across their lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Band {
    /// "All scenes" on a wide window: rows stacked.
    Stacked,
    /// "All scenes" on a phone: each row steps in, so a block is as wide as it can be.
    Stepped,
    /// A character lane: one band.
    One,
}

impl Band {
    /// Where row `row` starts across a lane at `top`, `thick` pixels thick, and its thickness.
    fn place(self, row: usize, top: f64, thick: f64) -> (f64, f64) {
        let room = 2.0f64.mul_add(-PAD, thick);
        let row = f64::from(u32::try_from(row).unwrap_or(0));
        match self {
            Self::Stacked => ((ROW + 2.0).mul_add(row, top + PAD), ROW),
            Self::Stepped => {
                let step = room / (f64::from(u32::try_from(ROWS).unwrap_or(3)) + 1.0);
                (step.mul_add(row, top + PAD), step.mul_add(-row, room))
            },
            Self::One => (top + PAD, room),
        }
    }
}

/// The stage on screen: the span, the axis length, the lanes scrolled and seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// Story time on the axis.
    pub span: Span,
    /// Its length in pixels.
    pub length: f64,
    /// Pixels of lanes scrolled away.
    pub scroll: f64,
    /// Pixels of lanes in view.
    pub thick: f64,
}

/// Every item on screen, lane by lane.
pub fn visible(model: &Model, lanes: &Lanes, view: View) -> Vec<Item> {
    let shows = |from: f64, to: f64| {
        let slack = SHORTEST * view.span.per_px;
        view.span.shows(from - slack, to + slack, view.length)
    };
    let mut found = Vec::new();
    for &(key, top) in &lanes.tops {
        let thick = lanes.lane(key).map_or(0.0, |l| l.1);
        if top + thick < view.scroll || top > view.scroll + view.thick {
            continue;
        }
        let Some(person) = key else {
            let on = model
                .blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| shows(b.start, b.end));
            found.extend(on.map(|(n, _)| Item::Block(None, n)));
            continue;
        };
        let Some(who) = model.people.get(person) else {
            continue;
        };
        for &(from, to) in &who.gaps {
            let (Some(a), Some(b)) = (model.blocks.get(from), model.blocks.get(to)) else {
                continue;
            };
            if shows(a.end, b.start) {
                found.push(Item::Gap(person, from, to));
            }
        }
        let blocks = who
            .blocks
            .iter()
            .filter(|&&n| model.blocks.get(n).is_some_and(|b| shows(b.start, b.end)));
        found.extend(blocks.map(|&n| Item::Block(key, n)));
        let marks = who
            .markers
            .iter()
            .filter(|&&n| model.markers.get(n).is_some_and(|m| shows(m.at, m.at)));
        found.extend(marks.map(|&n| Item::Mark(n)));
    }
    found
}

#[cfg(test)]
mod tests;
