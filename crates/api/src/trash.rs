//! The trash: what is in it, reading it, restoring with Undo. Deleting is `page.purge` (ADR 0036).

use serde::{Deserialize, Serialize};
use wa_domain::{Behavior, KindKey, PageId, SnapshotId, Timestamp};

use crate::{Call, Crumb, SnapshotInfo};

/// Where the page above a trashed page is now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParentNow {
    /// It had none: a top-level page.
    Top,
    /// Live: a restored page goes back under it.
    Here,
    /// In the trash too: a restored page stands on its own until that one is restored.
    Trashed,
    /// Deleted for good, or not on this device.
    Gone,
}

/// What deleting everything does with an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goes {
    /// It is deleted by its own [`crate::PurgePage`].
    Itself,
    /// It lies below another trashed page, whose deletion takes it along.
    WithAnother,
    /// It stays: it holds the only template of a kind other pages still have, and their
    /// sheets would go with it.
    NotYet,
}

/// A page in the trash, with the pages trashed together with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashEntry {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// How its kind behaves, so where it was: binder, wiki, inbox.
    pub behavior: Behavior,
    /// When it was moved to the trash.
    pub trashed: Timestamp,
    /// The pages it was under, root first.
    pub crumbs: Vec<Crumb>,
    /// Where the nearest of them is now.
    pub parent: ParentNow,
    /// Whether it is a conflict copy.
    pub conflict: bool,
    /// The start of its text, else its synopsis; empty when it has neither.
    pub excerpt: String,
    /// Words in it and in the pages a restore brings back with it.
    pub words: u32,
    /// How many pages below it a restore brings back too.
    pub with: u32,
    /// How many pages a deletion takes, itself included: also those below it that were
    /// trashed at another time.
    pub purges: u32,
    /// How many snapshots a deletion takes.
    pub snapshots: u32,
    /// Whether "all" deletes it, and how.
    pub goes: Goes,
    /// Names exactly what a deletion would take now, for [`crate::PurgePage`].
    pub seen: String,
}

/// Asks what is in the trash, newest first; pages trashed together are one entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListTrash;

impl Call for ListTrash {
    const NAME: &'static str = "trash.list";
    type Reply = Vec<TrashEntry>;
}

/// A trashed page below another, as listed when that one is read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashedBelow {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// Its own words.
    pub words: u32,
    /// Whether restoring the page read brings it back too.
    pub together: bool,
}

/// Everything written on a page, or on one of its snapshots, with links as words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashText {
    /// The title.
    pub title: String,
    /// The synopsis.
    pub synopsis: String,
    /// Other names.
    pub aliases: Vec<String>,
    /// Tags.
    pub tags: Vec<String>,
    /// Status, story date and the sheet: each filled field's label and value, in order.
    /// For a calendar its months and weekdays, for a template its fields.
    pub fields: Vec<(String, String)>,
    /// The text as typed, symbols and comments included.
    pub body: String,
}

/// A trashed page opened for reading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashReading {
    /// The page, as the list shows it.
    pub entry: TrashEntry,
    /// The page now, or the snapshot asked for.
    pub text: TrashText,
    /// What was noted about it elsewhere, each with what the note is on: reading marks,
    /// relationships, pins. Always the page's as it is now.
    pub notes: Vec<(String, String)>,
    /// Its snapshots, newest first.
    pub snapshots: Vec<SnapshotInfo>,
    /// The trashed pages below it, nearest first.
    pub below: Vec<TrashedBelow>,
}

/// Reads a trashed page, or one of its snapshots, changing nothing. `NotFound` when the page
/// is not in the trash (restored or deleted) or the snapshot is not its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadTrash {
    /// The page.
    pub id: PageId,
    /// One of its snapshots, instead of the page as it is now.
    #[serde(default)]
    pub snapshot: Option<SnapshotId>,
}

impl Call for ReadTrash {
    const NAME: &'static str = "trash.read";
    type Reply = TrashReading;
}

/// What a restore brought back; sent as it is in [`UndoRestore`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Restored {
    /// The pages, the one asked for first.
    pub pages: Vec<PageId>,
    /// When they had been trashed.
    pub trashed: Timestamp,
    /// Calendars among them that came back as another version of the one in use.
    pub demoted: Vec<PageId>,
    /// Where the page above the first one is.
    pub parent: ParentNow,
}

/// Restores a page as `page.restore` does, and answers what came back. `NotFound` when it is
/// not in the trash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoreTrash {
    /// The page.
    pub id: PageId,
}

impl Call for RestoreTrash {
    const NAME: &'static str = "trash.restore";
    type Reply = Restored;
}

/// Takes a restore back: exactly those pages, with the time they had, and no page added since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoRestore {
    /// What the restore answered.
    pub restored: Restored,
}

impl Call for UndoRestore {
    const NAME: &'static str = "trash.undo_restore";
    type Reply = ();
}
