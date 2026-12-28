//! `replace.run`: page by page, a snapshot, the page, its marks.

use wa_api::{ApiError, ReplaceTicked, Replaced, SkipReason, SkippedPage, TickedPage};
use wa_domain::{Finder, PageId, moved_to};

use super::page::{Names, changed, offset};
use super::undo::{ReplaceUndo, Step};
use super::{finder, is_copy, seen};
use crate::calls::history;
use crate::calls::scenes::carry::{self, Landed, Text};
use crate::calls::scenes::journal::{Work, random_name};
use crate::ctx::Ctx;
use crate::state::State;

/// Longest part of the words shown in a snapshot's label, in characters.
const LABEL: usize = 40;

/// One page done.
struct Done {
    step: Step,
    /// A mark could not be saved.
    marks_behind: bool,
}

/// Replaces the ticked places. Every page stands alone: one that cannot be changed is
/// skipped, with its reason, and the others go on.
pub(crate) fn run(cx: &mut Ctx<'_>, call: &ReplaceTicked) -> Result<Replaced, ApiError> {
    let finder = finder(&call.what)?;
    let names = Names::of(cx.state);
    let name = random_name()?;
    let label = label(call);
    let mut answer = Replaced::default();
    let mut steps = Vec::new();
    for ticked in &call.pages {
        match one(cx, call, ticked, (&finder, &names, &label)) {
            Ok(Some(done)) => {
                answer.pages += 1;
                answer.spots = answer.spots.saturating_add(offset(ticked.spots.len()));
                answer.marks_behind |= done.marks_behind;
                steps.push(done.step);
            },
            Ok(None) => {},
            Err(why) => answer.skipped.push(skipped(cx.state, ticked.id, why)),
        }
    }
    if !steps.is_empty() {
        answer.undo = Some(name);
        cx.state.replace_undo = ReplaceUndo { name, steps };
    }
    Ok(answer)
}

/// Changes one page; `None` when nothing on it would read differently.
fn one(
    cx: &mut Ctx<'_>,
    call: &ReplaceTicked,
    ticked: &TickedPage,
    (finder, names, label): (&Finder, &Names, &str),
) -> Result<Option<Done>, SkipReason> {
    let page = cx.state.live(ticked.id).map_err(|_gone| SkipReason::Gone)?;
    if is_copy(page) || seen(page) != ticked.seen {
        return Err(SkipReason::Changed);
    }
    let page = page.clone();
    let how = (&call.what, finder);
    let (after, body) = changed(cx.state, &page, how, &ticked.spots, names)?;
    if after == page {
        return Ok(None);
    }
    let unsaved = |_error: ApiError| SkipReason::NotSaved;
    history::take(cx, page.id, label.to_owned()).map_err(unsaved)?;
    let mut work = Work::new(cx);
    work.page(after, true).map_err(unsaved)?;
    let new = Text {
        page: page.id,
        body: &body.text,
    };
    let marks = carry::marks(&mut work, Text::of(&page), page.id, |old| Landed {
        on: new,
        at: moved_to(&body.edits, old),
    });
    Ok(Some(Done {
        marks_behind: marks.is_err(),
        step: Step {
            id: page.id,
            title: page.meta.title,
            changes: work.done(),
        },
    }))
}

/// What the snapshots are called.
fn label(call: &ReplaceTicked) -> String {
    let short = |text: &str| crate::text::head(text.trim(), LABEL);
    let find = short(&call.what.find);
    match short(&call.what.with).as_str() {
        "" => format!("Before removing “{find}”"),
        with => format!("Before replacing “{find}” with “{with}”"),
    }
}

/// A page left as it is, for the reply.
pub(super) fn skipped(state: &State, id: PageId, why: SkipReason) -> SkippedPage {
    let page = state.pages.get(&id).or_else(|| state.gone.get(&id));
    SkippedPage {
        id,
        title: page.map_or_else(String::new, |page| page.meta.title.clone()),
        why,
    }
}
