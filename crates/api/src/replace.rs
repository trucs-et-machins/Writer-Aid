//! Replacing a word or phrase across the book: a list to tick, the replacement, and taking it
//! back (ADR 0039).

use serde::{Deserialize, Serialize};
use wa_domain::{FieldKey, Match, PageId};

use crate::mentions::Excerpt;
use crate::{Call, PageSummary};

/// What to look for, where, and what to put there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceWhat {
    /// The word or phrase; blank space around it does not count.
    pub find: String,
    /// The new words, taken as they are but for spaces around them; empty removes the old ones.
    pub with: String,
    /// Whole words or parts, and whether capitals count. When they do, the new words are never
    /// adapted.
    pub how: Match,
    /// A book, part, chapter or scene with all under it; `None` for the whole manuscript.
    pub root: Option<PageId>,
    /// Also the pages of the wiki, and notes.
    pub wiki: bool,
}

/// Every place, without changing anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FindToReplace {
    /// What to look for.
    pub what: ReplaceWhat,
}

impl FindToReplace {
    /// Places listed at most.
    pub const LIMIT: usize = 5000;
}

/// The places found.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceList {
    /// Pages with a place: the manuscript in order, then the others by title.
    pub pages: Vec<ReplacePage>,
    /// There are more places than [`FindToReplace::LIMIT`]; only the listed ones can change.
    pub more: bool,
    /// Pages of the wiki or notes with these words in their title or other names. Those stay:
    /// renaming the page is the way.
    pub named: Vec<PageSummary>,
    /// Links in the pages searched that show the title of one of `named`.
    pub follow: u32,
    /// Conflict copies holding the words; they are never changed.
    pub copies: u32,
}

/// The places on one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacePage {
    /// The page.
    pub page: PageSummary,
    /// Its chapter or other parent, for the writer to tell scenes apart.
    pub under: Option<String>,
    /// Names this version of its text and details; sent back with the replacement.
    pub seen: String,
    /// The places, title first, then details, then text.
    pub spots: Vec<ReplaceSpot>,
}

/// One place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceSpot {
    /// Which place it is, sent back when ticked.
    pub at: SpotAt,
    /// The label of the sheet field, for one in a sheet.
    pub label: Option<String>,
    /// The words around it.
    pub excerpt: Excerpt,
    /// What will stand there.
    pub becomes: String,
    /// It is inside a `%%comment%%`.
    pub comment: bool,
    /// Why it may not be meant: it starts unticked.
    pub doubt: Option<SpotDoubt>,
    /// What may read wrong afterwards.
    pub hint: Option<SpotHint>,
}

/// Where on a page.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SpotAt {
    /// The text, or which detail.
    pub place: SpotPlace,
    /// Where in it, as a UTF-8 byte offset.
    pub offset: u32,
}

/// The parts of a page that are searched.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotPlace {
    /// The title, of manuscript pages only.
    Title,
    /// The synopsis.
    Synopsis,
    /// A text field of the sheet.
    Field(FieldKey),
    /// What a text field becomes at a story date: the change at this place in its list
    /// (ADR 0038).
    Change(FieldKey, u32),
    /// The text.
    Text,
}

/// Why a place may not be meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotDoubt {
    /// Part of a compound or another name.
    Compound,
    /// A name was typed, and this is written without its capital.
    Lowercase,
    /// `[[Title]]` links lead to this page by this title.
    LinkedTitle,
    /// It already stands inside the new words.
    AlreadyNew,
}

/// What may read wrong around the new words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpotHint {
    /// `d’` or `de`, `l’` or `le`.
    Elision,
    /// An apostrophe alone after the name.
    Possessive,
}

impl Call for FindToReplace {
    const NAME: &'static str = "replace.find";
    type Reply = ReplaceList;
}

/// Replaces the ticked places. Each page gets a snapshot first; one that is no longer as it
/// was listed is left alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceTicked {
    /// Exactly what the list was made with.
    pub what: ReplaceWhat,
    /// The pages with something ticked.
    pub pages: Vec<TickedPage>,
}

/// The ticked places of one page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickedPage {
    /// The page.
    pub id: PageId,
    /// [`ReplacePage::seen`].
    pub seen: String,
    /// The places.
    pub spots: Vec<SpotAt>,
}

/// What was replaced.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replaced {
    /// Names this replacement for [`UndoReplace`]; `None` when nothing changed.
    pub undo: Option<u64>,
    /// Pages changed.
    pub pages: u32,
    /// Places changed.
    pub spots: u32,
    /// Pages left as they were.
    pub skipped: Vec<SkippedPage>,
    /// Some marks could not follow onto the new words.
    pub marks_behind: bool,
}

/// A page left as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedPage {
    /// The page.
    pub id: PageId,
    /// Its title; empty when it is gone.
    pub title: String,
    /// Why.
    pub why: SkipReason,
}

/// Why a page was left as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// It changed since the list was made.
    Changed,
    /// It is in the trash, or deleted.
    Gone,
    /// The new words would open or break a comment, a link or a size tag.
    Markup,
    /// It could not be saved.
    NotSaved,
}

impl Call for ReplaceTicked {
    const NAME: &'static str = "replace.run";
    type Reply = Replaced;
}

/// Takes back the last replacement on every page that did not change since.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoReplace {
    /// The `undo` of the reply.
    pub undo: u64,
}

/// What an undo did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplaceUndone {
    /// Pages that are as they were before.
    pub pages: u32,
    /// Pages that stay as they are: `Changed` or `Gone` since, or `NotSaved`. Their snapshot
    /// has the text.
    pub left: Vec<SkippedPage>,
    /// Some marks could not follow.
    pub marks_behind: bool,
    /// Something could not be saved: the same undo can be asked again for it.
    pub again: bool,
}

impl Call for UndoReplace {
    const NAME: &'static str = "replace.undo";
    /// `NotFound` once another replacement followed, or the vault was locked.
    type Reply = ReplaceUndone;
}
