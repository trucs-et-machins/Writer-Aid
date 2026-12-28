//! `replace.undo`: takes back the last replacement, page by page, where nothing changed since.

use wa_api::{ApiError, ReplaceUndone, SkipReason, SkippedPage};
use wa_domain::PageId;

use super::run::skipped;
use crate::calls::scenes::back::{take_back, untouched};
use crate::calls::scenes::journal::Change;
use crate::ctx::Ctx;
use crate::state::State;

/// The last replacement, kept in memory until another one or the lock.
#[derive(Default)]
pub(crate) struct ReplaceUndo {
    /// Random, so an old `Undo` never takes back a newer one, also after a lock.
    pub(super) name: u64,
    pub(super) steps: Vec<Step>,
}

/// What was written for one page.
pub(super) struct Step {
    pub(super) id: PageId,
    pub(super) title: String,
    pub(super) changes: Vec<Change>,
}

/// Puts back every page that is still as the replacement left it, with its marks. The others
/// keep what was written since, and are named.
///
/// When a write fails the undo can be asked again: pages already back do not count as changed.
pub(crate) fn undo(cx: &mut Ctx<'_>, name: u64) -> Result<ReplaceUndone, ApiError> {
    if cx.state.replace_undo.name != name || cx.state.replace_undo.steps.is_empty() {
        return Err(ApiError::NotFound);
    }
    let last = core::mem::take(&mut cx.state.replace_undo);
    let mut answer = ReplaceUndone::default();
    for step in last.steps.iter().rev() {
        if !as_left(cx.state, step) {
            answer.left.push(left(cx.state, step));
        } else if let Err(error) = take_back(cx, &step.changes) {
            cx.state.replace_undo = last;
            return Err(error);
        } else {
            answer.pages += 1;
        }
    }
    answer.left.reverse();
    Ok(answer)
}

/// Whether the page of `step` says what the replacement left it with.
fn as_left(state: &State, step: &Step) -> bool {
    step.changes.iter().all(|change| match change {
        Change::Page(page) => untouched(state, page),
        Change::Mark(_) | Change::Pin(..) | Change::Relation(..) => true,
    })
}

/// A page that stays as it is.
fn left(state: &State, step: &Step) -> SkippedPage {
    let live = state.live(step.id).is_ok();
    let why = if live {
        SkipReason::Changed
    } else {
        SkipReason::Gone
    };
    let page = skipped(state, step.id, why);
    if page.title.is_empty() {
        return SkippedPage {
            title: step.title.clone(),
            ..page
        };
    }
    page
}
