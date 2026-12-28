//! The darlings jar: long cuts kept on this device for a while (ADR 0037).

use serde::{Deserialize, Serialize};
use wa_domain::{CutId, PageId, Timestamp};

use crate::Call;

/// What a save did with a long passage that left the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutNews {
    /// It is in the jar.
    Kept,
    /// The page was saved, but the jar could not be written: the passage is not kept.
    Failed,
}

/// Where the page a cut came from is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutPage {
    /// Live: the cut can go back.
    Here,
    /// In the trash.
    Trashed,
    /// Deleted for good, or not on this device.
    Gone,
}

/// A cut, as the list and the reading pane show it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutEntry {
    /// The cut.
    pub id: CutId,
    /// The page it came from.
    pub page: PageId,
    /// Where that page is now.
    pub now: CutPage,
    /// The page's title now, or at the time of the cut once it is gone.
    pub title: String,
    /// The title of the page above it, if there is one.
    pub under: Option<String>,
    /// When it was cut.
    pub at: Timestamp,
    /// Its words.
    pub words: u32,
    /// Days on which the app is opened until it leaves the jar.
    pub days_left: u32,
    /// The start of it, with links as words.
    pub excerpt: String,
    /// The passage, exactly as it was.
    pub text: String,
}

/// What the jar holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutList {
    /// The cuts, newest first.
    pub cuts: Vec<CutEntry>,
    /// Kept files that could not be read: damaged, or of a newer version.
    pub unreadable: u32,
}

/// Asks what the jar holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListCuts;

impl Call for ListCuts {
    const NAME: &'static str = "cut.list";
    type Reply = CutList;
}

/// Where a cut goes back in, and what to insert there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutSpot {
    /// UTF-8 byte offset in the page's text.
    pub at: u32,
    /// The passage with the blank space it needs there.
    pub insert: String,
    /// Whether that is where it was. If not, the place is gone or doubtful and `at` is the
    /// end of the page: ask the writer first.
    pub sure: bool,
}

/// Asks where a cut goes in `body`, the text of its page on screen. Changes nothing: the
/// editor inserts it, so Undo works, and the cut leaves the jar when the page is saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceCut {
    /// The cut.
    pub id: CutId,
    /// The exact text the editor shows.
    pub body: String,
}

impl Call for PlaceCut {
    const NAME: &'static str = "cut.place";
    type Reply = CutSpot;
}

/// Keeps a cut for good, as a new note; it leaves the jar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutToNote {
    /// The cut.
    pub id: CutId,
}

impl Call for CutToNote {
    const NAME: &'static str = "cut.to_note";
    type Reply = PageId;
}

/// Deletes one cut now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteCut {
    /// The cut.
    pub id: CutId,
}

impl Call for DeleteCut {
    const NAME: &'static str = "cut.delete";
    type Reply = ();
}

/// Deletes every cut on this device, unreadable ones too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmptyCuts;

impl Call for EmptyCuts {
    const NAME: &'static str = "cut.empty";
    type Reply = ();
}
