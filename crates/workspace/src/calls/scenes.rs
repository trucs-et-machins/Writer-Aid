//! `scene.split`, `scene.merge` and `scene.undo` (ADR 0033).
//!
//! Both change several files, so the order matters: snapshots, then the new or longer page,
//! then what follows the text (marks, pins, relationships, links), and only then the page
//! that gets shorter or goes to the trash. Stopped anywhere, text is there twice, never gone.

pub(in crate::calls) mod back;
pub(in crate::calls) mod carry;
mod details;
pub(in crate::calls) mod journal;
mod merge;
mod relink;
mod split;

pub(crate) use self::back::undo;
pub(crate) use self::journal::SceneUndo;
pub(crate) use self::merge::merge;
pub(crate) use self::split::split;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{ApiError, SceneRefusal};
use wa_domain::{Behavior, Page, PageId};

use crate::state::{State, invalid};
use crate::tree;

/// A refusal; nothing was changed.
const fn refused(why: SceneRefusal) -> ApiError {
    ApiError::Scene(why)
}

/// The live manuscript page `id`, refusing one with pages under it.
fn scene(state: &State, id: PageId) -> Result<&Page, ApiError> {
    let page = state.live(id)?;
    if state.behavior(&page.meta.kind) != Behavior::Manuscript {
        return Err(invalid("only manuscript pages can be split or merged"));
    }
    if has_pages(state, id) {
        return Err(refused(SceneRefusal::HasPages));
    }
    Ok(page)
}

/// Whether a page outside the trash sits under `id`.
fn has_pages(state: &State, id: PageId) -> bool {
    tree::siblings(state, Some(id), None)
        .iter()
        .any(|page| page.meta.trashed.is_none())
}

/// Whether sync or a stale save made `page` to keep a version for the writer to settle.
fn is_copy(page: &Page) -> bool {
    page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// An offset for a reply.
fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}
