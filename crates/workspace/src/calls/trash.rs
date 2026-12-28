//! `trash.list`, `trash.read`, `trash.restore` and `trash.undo_restore` (ADR 0036).
//! Restoring and deleting are those of `organize`: this only shows what they would do.

mod heap;
mod read;

use wa_api::{ApiError, ParentNow, Restored, TrashEntry};
use wa_domain::{PageId, is_hidden_kind};

use self::heap::Heap;
pub(crate) use self::read::read;
use super::organize;
use crate::ctx::Ctx;
use crate::state::State;

/// Every entry of the trash, newest first. Each trashed page is an entry or is counted with
/// one, so none is out of the writer's reach.
pub(crate) fn list(state: &State) -> Vec<TrashEntry> {
    let heap = Heap::new(state);
    let outermost = heap.outermost();
    let mut found: Vec<TrashEntry> = heap
        .groups()
        .into_iter()
        .filter_map(|id| heap.entry(id, outermost.contains(&id)))
        .collect();
    found.sort_by(|a, b| b.trashed.cmp(&a.trashed).then_with(|| a.id.cmp(&b.id)));
    found
}

/// What a deletion of `id` would take now. `NotFound` when it is gone, `Conflict` when it is
/// not in the trash any more.
pub(crate) fn seen(state: &State, id: PageId) -> Result<String, ApiError> {
    if state.page(id)?.meta.trashed.is_none() {
        return Err(ApiError::Conflict);
    }
    Ok(Heap::new(state).seen(&organize::purged_with(state, id)))
}

/// Restores a page with those trashed with it, and answers what an undo needs.
pub(crate) fn restore(cx: &mut Ctx<'_>, id: PageId) -> Result<Restored, ApiError> {
    let page = cx.state.page(id)?;
    let Some(trashed) = page
        .meta
        .trashed
        .filter(|_| !is_hidden_kind(&page.meta.kind))
    else {
        return Err(ApiError::NotFound);
    };
    let pages = organize::restored_with(cx.state, id, trashed);
    organize::restore(cx, id)?;
    Ok(Restored {
        pages,
        trashed,
        parent: parent_now(cx.state, id),
    })
}

/// Puts restored pages back in the trash with the time they had; those trashed or deleted
/// since stay as they are.
pub(crate) fn undo(cx: &mut Ctx<'_>, restored: &Restored) -> Result<(), ApiError> {
    for &id in &restored.pages {
        if cx.state.live(id).is_ok() {
            organize::set_trashed(cx, id, Some(restored.trashed))?;
        }
    }
    Ok(())
}

/// Where the page above `id` is.
fn parent_now(state: &State, id: PageId) -> ParentNow {
    let above = state.pages.get(&id).and_then(|page| page.meta.parent);
    match above.map(|parent| state.pages.get(&parent)) {
        None => ParentNow::Top,
        Some(None) => ParentNow::Gone,
        Some(Some(parent)) if parent.meta.trashed.is_some() => ParentNow::Trashed,
        Some(Some(_)) => ParentNow::Here,
    }
}
