//! The visual timeline: dated scenes with their chapter, part and characters, the lives of
//! those characters, dated relationships and continuity findings, all worked out in memory.

use serde::{Deserialize, Serialize};
use wa_domain::{PageId, StoryCalendar, StoryDate};

use crate::{Call, FindingKind, PageSummary};

/// A chapter or a part a scene belongs to, for colouring blocks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardGroup {
    /// The chapter or part page.
    pub id: PageId,
    /// Its title.
    pub title: String,
}

/// One dated manuscript page on the visual timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardScene {
    /// The page.
    pub page: PageSummary,
    /// Its date.
    pub date: StoryDate,
    /// How the date reads in the calendar.
    pub when: String,
    /// Index of its chapter in [`StoryBoard::groups`], if it sits in one.
    pub chapter: Option<u32>,
    /// Index of its part in [`StoryBoard::groups`], if it sits in one.
    pub part: Option<u32>,
    /// Indexes in [`StoryBoard::characters`] of the characters it names (link or name).
    pub characters: Vec<u32>,
}

/// A character named in at least one dated scene: one lane of the visual timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardCharacter {
    /// The character page.
    pub page: PageSummary,
    /// Birth (`start`) to death (`end`), as the continuity lint reads it.
    pub life: Option<StoryDate>,
    /// How the birth reads; empty without a life.
    pub born: String,
    /// How the death reads; empty without one.
    pub died: String,
}

/// A relationship with a start or an end day, touching a character of the board (ADR 0018).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardRelation {
    /// One page.
    pub from: PageId,
    /// The other page.
    pub to: PageId,
    /// The title of `from`.
    pub from_title: String,
    /// The title of `to`.
    pub to_title: String,
    /// What `from` is to `to`.
    pub label: String,
    /// What `to` is to `from`.
    pub back: String,
    /// The day it begins on.
    pub start: Option<i64>,
    /// The day it ends on.
    pub end: Option<i64>,
}

/// A character named in a scene dated after their death or before their birth.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardFinding {
    /// [`FindingKind::AfterDeath`] or [`FindingKind::BeforeBirth`].
    pub kind: FindingKind,
    /// The scene.
    pub scene: PageId,
    /// The character.
    pub character: PageId,
    /// The death or the birth as it reads.
    pub other_when: String,
}

/// Everything the visual timeline draws.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryBoard {
    /// The calendar dates are shown in.
    pub calendar: StoryCalendar,
    /// Chapters and parts of the dated scenes, in binder order.
    pub groups: Vec<BoardGroup>,
    /// Dated manuscript pages, in the order of `timeline.list`.
    pub scenes: Vec<BoardScene>,
    /// Scenes without a date, in binder order.
    pub undated: Vec<PageSummary>,
    /// Characters named in dated scenes, by first appearance in story order.
    pub characters: Vec<BoardCharacter>,
    /// Dated relationships touching those characters.
    pub relations: Vec<BoardRelation>,
    /// Characters named outside their lives.
    pub findings: Vec<BoardFinding>,
}

/// Asks for the visual timeline (trashed pages excluded).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetStoryBoard;

impl Call for GetStoryBoard {
    const NAME: &'static str = "timeline.board";
    type Reply = StoryBoard;
}
