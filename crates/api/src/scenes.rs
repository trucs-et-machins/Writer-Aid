//! Splitting a scene at the cursor, merging it with the next one, and taking either back
//! (ADR 0033).

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::Call;

/// Why a split, a merge or its undo was refused. Nothing was changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SceneRefusal {
    /// There is no text on one side of the cursor.
    NothingToSplit,
    /// The cursor is inside a `%%comment%%` or a `[[link]]`.
    InsideMarkup,
    /// One of the pages has pages under it.
    HasPages,
    /// The other page is no longer the next one.
    NotNext,
    /// The two pages are not of the same kind.
    DifferentKind,
    /// One of the pages is a conflict copy, to be settled first.
    ConflictCopy,
    /// A page changed since: the text the split was asked on, or a page to undo.
    Changed,
    /// This split or merge can no longer be undone: another one followed, or the vault was locked.
    UndoGone,
}

/// Moves the text after the cursor into a new page right below, of the same kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitScene {
    /// The page to split; a manuscript page without pages under it.
    pub id: PageId,
    /// Where the new page's text starts, as a UTF-8 byte offset of `base`.
    pub at: u32,
    /// The exact text on screen. If the page holds another one, nothing is changed.
    pub base: String,
}

/// What a split made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSplit {
    /// The new page.
    pub new: PageId,
    /// Names this split for [`UndoScene`].
    pub undo: u64,
}

impl Call for SplitScene {
    const NAME: &'static str = "scene.split";
    type Reply = SceneSplit;
}

/// Adds the next page's text to the end of this one, and moves the next page to the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeScenes {
    /// The page that stays.
    pub id: PageId,
    /// The page right after it under the same parent, as the writer saw it.
    pub next: PageId,
}

/// What a merge made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenesMerged {
    /// Where the added text starts, as a UTF-8 byte offset.
    pub at: u32,
    /// Both pages had a value for the same detail; the page that stays kept its own.
    pub differing: bool,
    /// Names this merge for [`UndoScene`].
    pub undo: u64,
}

impl Call for MergeScenes {
    const NAME: &'static str = "scene.merge";
    type Reply = ScenesMerged;
}

/// Takes back the last split or merge, unless one of its pages changed since.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoScene {
    /// The `undo` of the reply.
    pub undo: u64,
}

impl Call for UndoScene {
    const NAME: &'static str = "scene.undo";
    type Reply = ();
}
