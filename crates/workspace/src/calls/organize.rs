//! `page.move`, `page.trash`, `page.restore`, `page.purge` and `pages.titles`.

use wa_api::{ApiError, MovePage, TitleEntry};
use wa_domain::{Page, PageId, Timestamp};

use super::trash;
use crate::ctx::Ctx;
use crate::state::{State, invalid};
use crate::tree;

/// Moves a page under `parent`, right before `before` (last when `None`).
///
/// Refuses pages in the trash and moves that would put a page inside itself.
pub(crate) fn move_page(cx: &mut Ctx<'_>, call: &MovePage) -> Result<(), ApiError> {
    let mut page = cx.state.live(call.id)?.clone();
    if let Some(parent) = call.parent {
        cx.state.live(parent)?;
        if tree::is_within(cx.state, parent, call.id) {
            return Err(invalid("a page cannot move inside itself"));
        }
    }
    if call.before == Some(call.id) {
        return Err(invalid("a page cannot move before itself"));
    }
    if call.before.is_some() {
        tree::untie(cx, call.parent, Some(call.id))?;
    }
    let rank = tree::rank_before(cx.state, call.parent, call.before, Some(call.id))?;
    page.meta.parent = call.parent;
    page.meta.rank = rank;
    page.meta.updated = cx.now;
    cx.put_page(page)
}

/// Moves a page and the live pages below it to the trash, all marked with the same time. One
/// under a page trashed before stands on its own in the binder, so it stays (ADR 0036).
pub(crate) fn to_trash(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    cx.state.page(id)?;
    let now = cx.now;
    for member in tree::subtree(cx.state, id, |page| page.meta.trashed.is_none()) {
        if cx
            .state
            .pages
            .get(&member)
            .is_some_and(|page| page.meta.trashed.is_none())
        {
            set_trashed(cx, member, Some(now))?;
        }
    }
    Ok(())
}

/// Takes a page out of the trash, with the pages below it that were trashed together.
pub(crate) fn restore(cx: &mut Ctx<'_>, id: PageId) -> Result<(), ApiError> {
    let Some(when) = cx.state.page(id)?.meta.trashed else {
        return Ok(());
    };
    let members = restored_with(cx.state, id, when);
    for &member in &members {
        set_trashed(cx, member, None)?;
    }
    super::story::demote(cx, &members)
}

/// The pages a restore of `id`, trashed at `when`, brings back: `id`, then those below it.
pub(crate) fn restored_with(state: &State, id: PageId, when: Timestamp) -> Vec<PageId> {
    tree::subtree(state, id, |page| page.meta.trashed == Some(when))
}

/// Deletes a trashed page for good, with the trashed pages below it; tombstones remain.
/// Refused if the writer agreed to something else (`seen`, ADR 0036).
pub(crate) fn purge(cx: &mut Ctx<'_>, id: PageId, seen: Option<&str>) -> Result<(), ApiError> {
    if let Some(seen) = seen
        && trash::seen(cx.state, id)? != seen
    {
        return Err(ApiError::Conflict);
    }
    if cx.state.page(id)?.meta.trashed.is_none() {
        return Err(invalid("only pages in the trash can be purged"));
    }
    let doomed = purged_with(cx.state, id);
    if holds_needed_template(cx.state, &doomed) {
        return Err(invalid("pages of that kind still need this template"));
    }
    for member in doomed {
        cx.purge(member)?;
    }
    Ok(())
}

/// The pages a purge of `id` takes: `id`, then the trashed pages below it.
pub(crate) fn purged_with(state: &State, id: PageId) -> Vec<PageId> {
    tree::subtree(state, id, |page| page.meta.trashed.is_some())
}

/// Whether `doomed` holds the last template of a kind that a page outside it still has,
/// trashed pages included: they may come back.
pub(crate) fn holds_needed_template(state: &State, doomed: &[PageId]) -> bool {
    let kinds = doomed
        .iter()
        .filter_map(|id| Some(&state.pages.get(id)?.meta.template.as_ref()?.kind));
    kinds.into_iter().any(|kind| {
        let mut others = state.pages.values().filter(|it| !doomed.contains(&it.id));
        let defines = |it: &Page| {
            it.meta
                .template
                .as_ref()
                .is_some_and(|spec| spec.kind == *kind)
        };
        let used = others.clone().any(|it| it.meta.kind == *kind);
        used && !others.any(defines)
    })
}

/// Every page not in the trash, as a link target, in title order.
pub(crate) fn titles(state: &State) -> Vec<TitleEntry> {
    state.derived.titles().cloned().collect()
}

fn set_trashed(cx: &mut Ctx<'_>, id: PageId, trashed: Option<Timestamp>) -> Result<(), ApiError> {
    let Some(mut page) = cx.state.pages.get(&id).cloned() else {
        return Ok(());
    };
    page.meta.trashed = trashed;
    page.meta.updated = cx.now;
    cx.put_page(page)
}
