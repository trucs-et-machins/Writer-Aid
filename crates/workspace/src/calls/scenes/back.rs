//! Taking back a split or merge (`scene.undo`), or the part of one that was written.

use std::collections::BTreeSet;

use wa_api::{ApiError, SceneRefusal};
use wa_domain::{Mark, MarkRecord, Page, PageId, Pin, Relation};

use super::journal::{Change, PageChange};
use super::{has_pages, refused};
use crate::backlinks::names;
use crate::ctx::Ctx;
use crate::state::State;

/// `scene.undo`: takes back the last split or merge, unless one of its pages changed since.
pub(crate) fn undo(cx: &mut Ctx<'_>, name: u64) -> Result<(), ApiError> {
    let last = core::mem::take(&mut cx.state.scene_undo);
    if last.name != name || last.changes.is_empty() {
        cx.state.scene_undo = last;
        return Err(refused(SceneRefusal::UndoGone));
    }
    let as_left = last.changes.iter().all(|change| can_undo(cx.state, change))
        && attached(cx.state, &last.changes).is_subset(&last.attached);
    let outcome = if as_left {
        take_back(cx, &last.changes)
    } else {
        Err(refused(SceneRefusal::Changed))
    };
    if outcome.is_err() {
        cx.state.scene_undo = last;
    }
    outcome
}

/// The marks on the pages an undo needs, and everything that names a page it would trash:
/// pins, relationships, snapshots and pages linking there.
pub(super) fn attached(state: &State, changes: &[Change]) -> BTreeSet<[u8; 16]> {
    let (mut needed, mut new) = (BTreeSet::new(), BTreeSet::new());
    for change in changes {
        if let Change::Page(page) = change
            && page.needed
        {
            needed.insert(page.after.id);
            if page.before.is_none() {
                new.insert(page.after.id);
            }
        }
    }
    let mut found = BTreeSet::new();
    for record in state.marks.values() {
        if let MarkRecord::Live(mark) = record
            && needed.contains(&mark.page)
        {
            found.insert(*mark.id.as_bytes());
        }
    }
    let pins = state.pins.all().filter(|pin| new.contains(&pin.page));
    found.extend(pins.map(|pin| *pin.id.as_bytes()));
    let relations = state.relations.values();
    let relations = relations.filter(|it| new.contains(&it.from) || new.contains(&it.to));
    found.extend(relations.map(|it| *it.id.as_bytes()));
    let snapshots = state.snapshots.values().filter(|it| new.contains(&it.page));
    found.extend(snapshots.map(|it| *it.id.as_bytes()));
    for page in new.iter().filter_map(|id| state.pages.get(id)) {
        let sources = state.derived.sources(page.id, &names(page));
        found.extend(sources.iter().map(|id| *id.as_bytes()));
    }
    found
}

/// Whether the undo can go on: every page it needs is as it was left.
fn can_undo(state: &State, change: &Change) -> bool {
    match change {
        Change::Page(page) => !page.needed || untouched(state, page),
        Change::Mark(_) | Change::Pin(..) | Change::Relation(..) => true,
    }
}

/// Whether a page is still as it was left, or already put back by an earlier try.
pub(in crate::calls) fn untouched(state: &State, change: &PageChange) -> bool {
    let after = &change.after;
    let Some(now) = state.pages.get(&after.id) else {
        return false;
    };
    if let Some(before) = &change.before {
        return same(now, after) || same(now, before);
    }
    let mut live = now.clone();
    live.meta.trashed = None;
    same(&live, after) && !has_pages(state, after.id)
}

/// Whether two versions of a page say the same; its place in the binder and its time of
/// change do not count.
fn same(now: &Page, then: &Page) -> bool {
    *now == placed(then.clone(), now)
}

/// `page` where `at` is now.
fn placed(mut page: Page, at: &Page) -> Page {
    page.meta.parent = at.meta.parent;
    page.meta.rank = at.meta.rank.clone();
    page.meta.updated = at.meta.updated;
    page
}

/// Undoes changes, last first: so the longer page is back before the other goes. Pages that
/// changed since stay as they are, with their marks.
pub(in crate::calls) fn take_back(cx: &mut Ctx<'_>, changes: &[Change]) -> Result<(), ApiError> {
    let left: Vec<PageId> = changes
        .iter()
        .filter_map(|change| match change {
            Change::Page(page) if !untouched(cx.state, page) => Some(page.after.id),
            Change::Page(_) | Change::Mark(_) | Change::Pin(..) | Change::Relation(..) => None,
        })
        .collect();
    for change in changes.iter().rev() {
        match change {
            Change::Page(page) => page_back(cx, page)?,
            Change::Mark(mark) if left.contains(&mark.0.page) => {},
            Change::Mark(mark) => mark_back(cx, &mark.0, &mark.1)?,
            Change::Pin(id, from, to) => {
                let held = cx.state.pins.get(*id).filter(|pin| pin.page == *to);
                if let Some(pin) = held.cloned() {
                    put_pin(cx, pin, *from)?;
                }
            },
            Change::Relation(id, from, to) => {
                let held = cx.state.relations.get(id).filter(|it| it.touches(*to));
                if let Some(relation) = held.cloned() {
                    put_relation(cx, relation, *to, *from)?;
                }
            },
        }
    }
    Ok(())
}

/// Puts a page back where it is now, or a new one in the trash; not if it changed since.
fn page_back(cx: &mut Ctx<'_>, change: &PageChange) -> Result<(), ApiError> {
    let (before, after) = (&change.before, &change.after);
    let Some(now) = cx.state.pages.get(&after.id).filter(|now| same(now, after)) else {
        return Ok(());
    };
    let mut page = placed(before.as_ref().unwrap_or(after).clone(), now);
    if before.is_none() {
        page.meta.trashed = Some(cx.now);
    }
    page.meta.updated = cx.now;
    cx.put_page(page)
}

/// Puts a mark back on its passage; a note edited or a mark ticked since stays so.
fn mark_back(cx: &mut Ctx<'_>, before: &Mark, after: &Mark) -> Result<(), ApiError> {
    let Some(MarkRecord::Live(now)) = cx.state.marks.get(&after.id) else {
        return Ok(());
    };
    if (now.page, &now.anchor) != (after.page, &after.anchor) {
        return Ok(());
    }
    let mark = Mark {
        page: before.page,
        anchor: before.anchor.clone(),
        updated: cx.now,
        ..(**now).clone()
    };
    cx.put_mark(MarkRecord::Live(Box::new(mark)))
}

/// Saves with the page changed.
pub(super) fn put_pin(cx: &mut Ctx<'_>, pin: Pin, page: PageId) -> Result<(), ApiError> {
    let updated = cx.now;
    cx.put_pin(Pin {
        page,
        updated,
        ..pin
    })
}

/// Saves with the page changed.
pub(super) fn put_relation(
    cx: &mut Ctx<'_>,
    relation: Relation,
    from: PageId,
    to: PageId,
) -> Result<(), ApiError> {
    let end = |page: PageId| if page == from { to } else { page };
    let updated = cx.now;
    cx.put_relation(Relation {
        from: end(relation.from),
        to: end(relation.to),
        updated,
        ..relation
    })
}
