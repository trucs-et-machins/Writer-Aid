//! Cast by chapter: which characters each chapter names, and how often, in reading order.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::Call;

/// A page named on the grid: a book, a character or a scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastPage {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
}

/// One column: a chapter with the pages under it, or a manuscript page outside any chapter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastColumn {
    /// The chapter, or the page itself.
    pub page: CastPage,
    /// The chapter's number in the manuscript, as setups and payoffs show it.
    pub number: Option<u32>,
    /// Index in [`CastByChapter::books`] of the book it is in, if any.
    pub book: Option<u32>,
    /// Whether an absence counts it: a chapter or a loose scene with words in it.
    pub counts: bool,
    /// Its pages with text, in reading order.
    pub scenes: Vec<CastPage>,
}

/// How one page of a column names a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastSpot {
    /// Index in [`CastColumn::scenes`].
    pub scene: u32,
    /// Links and names in plain text, as `page.appearances` counts them.
    pub mentions: u32,
    /// Byte offset of the first one in the page's body.
    pub at: u32,
}

/// A character in one column.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastCell {
    /// Index in [`CastByChapter::columns`].
    pub column: u32,
    /// The pages naming the character, in reading order; never empty.
    pub spots: Vec<CastSpot>,
}

/// A character named somewhere in the manuscript.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastMember {
    /// The character.
    pub page: CastPage,
    /// The columns naming them, in reading order; never empty.
    pub cells: Vec<CastCell>,
}

/// The grid of characters and chapters.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CastByChapter {
    /// The books the columns are in, in reading order.
    pub books: Vec<CastPage>,
    /// Chapters in reading order, with the pages outside chapters where they stand.
    pub columns: Vec<CastColumn>,
    /// Live characters named in the manuscript, by first appearance.
    pub members: Vec<CastMember>,
    /// Live characters the manuscript never names, by title.
    pub unseen: Vec<CastPage>,
}

/// Asks for the grid (trashed pages and conflict copies of characters left out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetCast;

impl Call for GetCast {
    const NAME: &'static str = "cast.by_chapter";
    type Reply = CastByChapter;
}
