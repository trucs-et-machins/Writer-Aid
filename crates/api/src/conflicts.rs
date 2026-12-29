//! Conflicts to settle: one list for the sync panel, the desk card and the status count.

use serde::{Deserialize, Serialize};
use wa_domain::{MarkId, PageId, PinId, RelationId};

use crate::Call;

/// One open conflict the writer can settle, with what it names and where it is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "sort", rename_all = "snake_case")]
pub enum Conflict {
    /// A page that is a conflict copy. Shown on its own page.
    Page {
        /// The page.
        id: PageId,
        /// Its title.
        title: String,
    },
    /// A relationship that is a conflict copy. Shown on one of its pages.
    Relation {
        /// The relationship.
        id: RelationId,
        /// The page it is shown on: a live end that is not in the trash.
        page: PageId,
        /// That page's title.
        page_title: String,
        /// What the page is to the other one, such as "mentor of".
        label: String,
    },
    /// A reading mark that lost a conflict. Listed in the revision queue.
    Mark {
        /// The mark.
        id: MarkId,
        /// Its page; the page may be gone.
        page: PageId,
        /// The page's title, empty when it is gone.
        page_title: String,
        /// The passage as it was marked.
        quote: String,
    },
    /// A setup or payoff that lost a conflict. Shown in the reading view, or in the ledger
    /// once its passage is gone, and deleted from the list itself.
    StoryMark {
        /// The mark.
        id: MarkId,
        /// Its page, which is here and not in the trash.
        page: PageId,
        /// The page's title.
        page_title: String,
        /// The passage as it was marked.
        quote: String,
        /// Whether the passage is still in the page, so the reading view can show it.
        found: bool,
    },
    /// A pin that lost a conflict, on a map that is here. Shown on its map.
    Pin {
        /// The pin.
        id: PinId,
        /// The map it sits on.
        map: PageId,
        /// The map's title.
        map_title: String,
        /// Its label, empty when none.
        label: String,
    },
}

/// Lists every open conflict, one item each. Its length is the count the status shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListConflicts;

impl Call for ListConflicts {
    const NAME: &'static str = "conflict.list";
    type Reply = Vec<Conflict>;
}
