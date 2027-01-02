//! Echo finder: phrases that come back in the manuscript, worked out in memory on request
//! (ADR 0044). Nothing is stored: a hidden phrase is remembered by the screen until the lock.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::{Call, Excerpt, PageSummary};

/// Where a phrase stands in a page's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoSpot {
    /// The page.
    pub page: PageId,
    /// Byte offset in its text.
    pub at: u32,
    /// Its length in bytes there.
    pub len: u32,
}

/// A chapter (or a page outside every chapter) holding a phrase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoChapter {
    /// Its number in the manuscript, when it is a chapter.
    pub number: Option<u32>,
    /// Its title.
    pub title: String,
    /// Places in it.
    pub count: u32,
}

/// One phrase that comes back.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Echo {
    /// What "Hide" remembers, in memory only: the phrase as compared.
    pub key: String,
    /// The phrase as written most often.
    pub phrase: String,
    /// Words between the two places nearest to each other.
    pub nearest: u32,
    /// Its chapters, in binder order.
    pub chapters: Vec<EchoChapter>,
    /// Every place, in binder order.
    pub spots: Vec<EchoSpot>,
}

/// The phrases that come back, strongest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoList {
    /// The phrases, at most [`FindEchoes::LIMIT`].
    pub echoes: Vec<Echo>,
    /// Whether weaker ones were left out.
    pub more: bool,
}

/// Asks for the phrases that come back in the manuscript.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindEchoes;

/// A place shown in its sentence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EchoPlace {
    /// The page to open.
    pub page: PageSummary,
    /// The title of the page above it.
    pub under: Option<String>,
    /// Byte offset in the page's text to open it at.
    pub at: u32,
    /// The text around the place.
    pub excerpt: Excerpt,
}

/// Asks for places of one phrase in their sentences. A place whose page is gone or no longer
/// says the phrase is left out.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowEchoes {
    /// The phrase, as [`Echo::key`] gave it.
    pub key: String,
    /// The places, as [`Echo::spots`] gave them.
    pub spots: Vec<EchoSpot>,
}

impl FindEchoes {
    /// Phrases listed at most.
    pub const LIMIT: usize = 200;
}

impl Call for FindEchoes {
    const NAME: &'static str = "echo.list";
    type Reply = EchoList;
}

impl Call for ShowEchoes {
    const NAME: &'static str = "echo.show";
    type Reply = Vec<EchoPlace>;
}

/// Shows counts only: the phrase is the writer's text.
impl core::fmt::Debug for Echo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Echo")
            .field("nearest", &self.nearest)
            .field("spots", &self.spots.len())
            .finish_non_exhaustive()
    }
}

/// Shows counts only: the key is the writer's text.
impl core::fmt::Debug for ShowEchoes {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ShowEchoes")
            .field("spots", &self.spots.len())
            .finish_non_exhaustive()
    }
}
