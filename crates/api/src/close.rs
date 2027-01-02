//! Words in the manuscript that are close to a wiki name but not equal (ADR 0046).
//!
//! Nothing here changes anything: a fix is a `replace.run` of the spot, undone by `replace.undo`.

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::mentions::Excerpt;
use crate::{Call, PageSummary};

/// How close the word is to the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseHow {
    /// Only accents, capitals, apostrophes, hyphens or spaces differ.
    Same,
    /// It sounds like the name, or two letters changed places.
    Sound,
    /// One letter is missing, added or another one.
    Letter,
}

/// One place of a word that is close to a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseSpot {
    /// The scene (or any manuscript page with text).
    pub scene: PageId,
    /// Its title.
    pub title: String,
    /// Names this version of the page, as [`crate::ReplacePage::seen`] does.
    pub seen: String,
    /// Byte offset of the word in the body.
    pub at: u32,
    /// The sentence around it.
    pub excerpt: Excerpt,
}

/// A word close to a wiki name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseName {
    /// The word as written in the text.
    pub found: String,
    /// The word of the name it is close to.
    pub name: String,
    /// The wiki page with that name.
    pub page: PageSummary,
    /// How close they are.
    pub how: CloseHow,
    /// Rare next to the name and never in one sentence with it: hardly another person.
    pub rare: bool,
    /// Where it stands, in reading order.
    pub spots: Vec<CloseSpot>,
}

/// The words found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseList {
    /// By first place in reading order.
    pub list: Vec<CloseName>,
    /// There are more places than [`CloseNames::SPOTS`].
    pub more: bool,
}

/// Asks for the words in the manuscript that are close to a wiki name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseNames;

impl CloseNames {
    /// Most places answered, over all words.
    pub const SPOTS: usize = 200;
}

impl Call for CloseNames {
    const NAME: &'static str = "names.close";
    type Reply = CloseList;
}
