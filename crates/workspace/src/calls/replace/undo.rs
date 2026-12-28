//! `replace.undo`: takes back the last replacement, page by page, where nothing changed since.

use core::ops::Range;
use std::collections::BTreeSet;

use wa_api::{ApiError, ReplaceUndone, SkipReason, SkippedPage};
use wa_domain::{PageId, reversed};

use super::marks;
use super::run::skipped;
use crate::calls::scenes::back::{take_back, untouched};
use crate::calls::scenes::journal::{Change, Work};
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
    /// How its text changed.
    pub(super) edits: Vec<(Range<usize>, usize)>,
    pub(super) changes: Vec<Change>,
}

/// Puts back every page that is still as the replacement left it, with its marks. The others
/// keep what was written since, and are named.
///
/// What cannot be saved does not stop the rest, and stays for the same undo asked again.
pub(crate) fn undo(cx: &mut Ctx<'_>, name: u64) -> Result<ReplaceUndone, ApiError> {
    if cx.state.replace_undo.name != name || cx.state.replace_undo.steps.is_empty() {
        return Err(ApiError::NotFound);
    }
    let last = core::mem::take(&mut cx.state.replace_undo);
    let mut answer = ReplaceUndone::default();
    let mut waiting = Vec::new();
    for step in last.steps {
        if !as_left(cx.state, &step) {
            answer.left.push(left(cx.state, &step));
            continue;
        }
        match back(cx, &step) {
            Ok(marks_behind) => {
                answer.pages += 1;
                answer.marks_behind |= marks_behind;
                if marks_behind {
                    waiting.push(step);
                }
            },
            Err(_unsaved) => {
                let page = skipped(cx.state, step.id, SkipReason::NotSaved);
                answer.left.push(page);
                waiting.push(step);
            },
        }
    }
    answer.again = !waiting.is_empty();
    cx.state.replace_undo = ReplaceUndo {
        name,
        steps: waiting,
    };
    Ok(answer)
}

/// Puts one page back, then its marks, also those made since; answers whether a mark could
/// not follow. Fails only if the page could not be saved.
fn back(cx: &mut Ctx<'_>, step: &Step) -> Result<bool, ApiError> {
    let after = cx.state.page(step.id)?.clone();
    let (mut moved, mut behind) = (BTreeSet::new(), false);
    for change in &step.changes {
        let one = take_back(cx, core::slice::from_ref(change));
        if let Change::Mark(marks) = change {
            moved.insert(marks.0.id);
            behind |= one.is_err();
        } else {
            one?;
        }
    }
    let before = cx.state.page(step.id)?.body.clone();
    if before != after.body {
        let mut since = marks::on(cx.state, step.id);
        since.retain(|mark| !moved.contains(&mark.id));
        let edits = reversed(&step.edits);
        behind |= marks::follow(&mut Work::new(cx), since, (&after, &before), &edits);
    }
    Ok(behind)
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
