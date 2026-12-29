//! Seeing what changed since a snapshot, and putting one paragraph back as it was (ADR 0040).

use serde::{Deserialize, Serialize};
use wa_domain::{Comparison, PageId, SnapshotId};

use crate::{Call, Saved, SnapshotInfo};

/// A snapshot compared with the page as it is now, or with another of its snapshots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotCompared {
    /// The page's title now.
    pub title: String,
    /// Whether the page is in the trash: nothing can be brought back.
    pub trashed: bool,
    /// The older of the two versions.
    pub earlier: SnapshotInfo,
    /// The newer one; `None` for the page as it is now.
    pub later: Option<SnapshotInfo>,
    /// Words in the newer version.
    pub words: u32,
    /// The title in the older version, if the newer one has another.
    pub title_was: Option<String>,
    /// Whether the synopsis, status or sheet differ: only the text is compared.
    pub details_differ: bool,
    /// The two texts, links as the words they show.
    pub text: Comparison,
    /// The passages of `text` that can be put back as they were, rising: old wording or a
    /// removed one returned, an added one taken out.
    pub back: Vec<usize>,
    /// Names exactly the two texts compared, for [`BringBack`].
    pub seen: String,
}

/// Compares a page's snapshot with its text now, or with another snapshot; changes nothing.
/// `NotFound` when the page or a snapshot of it is gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareSnapshot {
    /// The page.
    pub page: PageId,
    /// One of its snapshots.
    pub snapshot: SnapshotId,
    /// Another of them, instead of the page as it is now. The older one always comes first.
    #[serde(default)]
    pub with: Option<SnapshotId>,
}

impl Call for CompareSnapshot {
    const NAME: &'static str = "snapshot.compare";
    type Reply = SnapshotCompared;
}

/// Puts one passage back as the snapshot had it, as an ordinary save of the page's text; an
/// added passage is taken out.
/// `Conflict`, nothing changed, if the page is not what the writer was shown any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BringBack {
    /// The page.
    pub page: PageId,
    /// The snapshot it was compared with.
    pub snapshot: SnapshotId,
    /// The passage, one of [`SnapshotCompared::back`].
    pub passage: usize,
    /// [`SnapshotCompared::seen`], as shown.
    pub seen: String,
}

impl Call for BringBack {
    const NAME: &'static str = "snapshot.bring_back";
    type Reply = BroughtBack;
}

/// A passage that was put back as it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BroughtBack {
    /// What to send to take it back.
    pub undo: UndoBringBack,
    /// How the page was saved.
    pub saved: Saved,
}

/// Takes a [`BringBack`] back. `Conflict`, nothing changed, if the page was changed since.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoBringBack {
    /// The page.
    pub page: PageId,
    /// Its text before.
    pub before: String,
    /// Its text after.
    pub after: String,
}

impl Call for UndoBringBack {
    const NAME: &'static str = "snapshot.undo_bring_back";
    type Reply = Saved;
}
