//! The visual timeline's world, built once from `timeline.board`.
//!
//! Blocks on their days, stacked in rows where they overlap; one lane per character with its scenes and the gaps
//! between them; markers. Pure, so tested without a browser.

use wa_api::{BoardGroup, PageSummary, StoryBoard};
use wa_domain::{PageId, StoryCalendar, StoryDate, StoryMoment, minutes};

use super::marks::{Marker, markers};
use super::rows::gaps;
pub use super::rows::stack;
use crate::screens::page::text::shown_title;

/// Rows the "All scenes" lane stacks overlapping blocks in.
pub const ROWS: usize = 3;
/// How long a scene with a time of day lasts on the axis: an hour.
const TIMED: f64 = 1.0 / 24.0;

/// A dated scene on the axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// The page.
    pub page: PageId,
    /// Its title as shown.
    pub title: String,
    /// Its date as it reads.
    pub when: String,
    /// Its synopsis.
    pub synopsis: String,
    /// Where it starts and ends, in days.
    pub start: f64,
    /// See `start`.
    pub end: f64,
    /// Its chapter and part, as indexes into `Model::groups`.
    pub chapter: Option<u32>,
    /// See `chapter`.
    pub part: Option<u32>,
    /// Its row in the "All scenes" lane.
    pub row: usize,
    /// The characters it names, as indexes into `Model::people`.
    pub people: Vec<usize>,
}

/// A character with a lane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The page.
    pub page: PageId,
    /// Its title as shown.
    pub title: String,
    /// The blocks naming them, in story order.
    pub blocks: Vec<usize>,
    /// Absences: the block reaching furthest so far, and the next one starting after it.
    pub gaps: Vec<(usize, usize)>,
    /// Their markers.
    pub markers: Vec<usize>,
    /// "Born …, died …"; empty without a life.
    pub life: String,
}

/// Everything the visual timeline draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// The calendar the axis reads in.
    pub calendar: StoryCalendar,
    /// Chapters and parts.
    pub groups: Vec<BoardGroup>,
    /// Dated scenes, in story order.
    pub blocks: Vec<Block>,
    /// Characters with a lane, by first appearance.
    pub people: Vec<Person>,
    /// Births, deaths, relationship days and findings.
    pub markers: Vec<Marker>,
    /// Scenes without a date.
    pub undated: Vec<PageSummary>,
    /// The scene being edited when opened from a page ("today in the story").
    pub today: Option<usize>,
}

impl Model {
    /// The world of a board.
    pub fn new(board: StoryBoard) -> Self {
        let mut blocks: Vec<Block> = board.scenes.iter().map(block).collect();
        stack(&mut blocks);
        let mut people: Vec<Person> = board
            .characters
            .iter()
            .map(|c| Person {
                page: c.page.id,
                title: shown_title(&c.page.title),
                blocks: Vec::new(),
                gaps: Vec::new(),
                markers: Vec::new(),
                life: life(&c.born, &c.died),
            })
            .collect();
        for (n, block) in blocks.iter().enumerate() {
            for &who in &block.people {
                if let Some(person) = people.get_mut(who) {
                    person.blocks.push(n);
                }
            }
        }
        for person in &mut people {
            person.gaps = gaps(&blocks, &person.blocks);
        }
        let markers = markers(&board, &blocks);
        for (n, marker) in markers.iter().enumerate() {
            if let Some(person) = people.get_mut(marker.person) {
                person.markers.push(n);
            }
        }
        Self {
            calendar: board.calendar,
            groups: board.groups,
            blocks,
            people,
            markers,
            undated: board.undated,
            today: None,
        }
    }

    /// The first and last day any block covers.
    pub fn extent(&self) -> Option<(f64, f64)> {
        let first = self.blocks.iter().map(|b| b.start).reduce(f64::min)?;
        let last = self.blocks.iter().map(|b| b.end).reduce(f64::max)?;
        Some((first, last))
    }

    /// Where the scene being edited starts, if the timeline was opened from it.
    pub fn today_start(&self) -> Option<f64> {
        self.blocks.get(self.today?).map(|b| b.start)
    }

    /// The block of a page, if dated.
    pub fn block_of(&self, page: PageId) -> Option<usize> {
        self.blocks.iter().position(|b| b.page == page)
    }

    /// A character's longest absence: its length in days, and the scene it follows.
    pub fn longest_gap(&self, person: usize) -> Option<(f64, usize)> {
        let who = self.people.get(person)?;
        let gap = |&(from, to): &(usize, usize)| {
            Some((
                self.blocks.get(to)?.start - self.blocks.get(from)?.end,
                from,
            ))
        };
        who.gaps
            .iter()
            .filter_map(gap)
            .max_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// A group's title.
    pub fn group(&self, n: Option<u32>) -> Option<String> {
        let at = usize::try_from(n?).ok()?;
        self.groups.get(at).map(|g| shown_title(&g.title))
    }
}

/// One scene as a block (not stacked yet).
fn block(scene: &wa_api::BoardScene) -> Block {
    let (start, end) = extent(&scene.date);
    Block {
        page: scene.page.id,
        title: shown_title(&scene.page.title),
        when: scene.when.clone(),
        synopsis: scene.page.synopsis.clone(),
        start,
        end,
        chapter: scene.chapter,
        part: scene.part,
        row: 0,
        people: scene
            .characters
            .iter()
            .filter_map(|n| usize::try_from(*n).ok())
            .collect(),
    }
}

/// Where a moment falls: its day, plus its time of day as a fraction when it has one.
pub fn moment(at: &StoryMoment) -> (f64, bool) {
    let day = f64::from(i32::try_from(at.day).unwrap_or(0));
    match minutes(&at.time) {
        Some(m) => (day + f64::from(m) / 1_440.0, true),
        None => (day, false),
    }
}

/// The days a date covers: a whole day without a time, an hour with one, a range to the
/// end of its last day (or its end time).
pub fn extent(date: &StoryDate) -> (f64, f64) {
    let (start, timed) = moment(&date.start);
    let after = |at: f64, clock: bool| if clock { at + TIMED } else { at.floor() + 1.0 };
    let end = date.end.as_ref().map_or_else(
        || after(start, timed),
        |end| {
            let (at, clock) = moment(end);
            if clock {
                at.max(start + TIMED)
            } else {
                after(at, false)
            }
        },
    );
    (start, end.max(start + TIMED))
}

/// "Born 3 Thaw, Year 400 · died …".
fn life(born: &str, died: &str) -> String {
    match (born.is_empty(), died.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!("Born {born}"),
        (false, false) => format!("Born {born} · died {died}"),
    }
}

/// Tests, and a small board other tests share.
#[cfg(test)]
pub mod tests;
