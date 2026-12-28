//! What a split or merge changed, in order, so it can be taken back: at once when a write
//! fails, or later by `scene.undo`. Kept in memory only, for the last one.

use std::collections::BTreeSet;

use wa_api::ApiError;
use wa_domain::{Mark, MarkRecord, Page, PageId, Pin, PinId, Relation, RelationId};

use super::back::{attached, put_pin, put_relation, take_back};
use crate::ctx::Ctx;
use crate::state::fresh;

/// One file written.
pub(in crate::calls) enum Change {
    /// A page, new or changed.
    Page(Box<PageChange>),
    /// A mark that moved to another page or got a new anchor: before and after.
    Mark(Box<(Mark, Mark)>),
    /// A pin that names another page: the one before and the one after.
    Pin(PinId, PageId, PageId),
    /// A relationship that names another page: the one before and the one after.
    Relation(RelationId, PageId, PageId),
}

/// A page written: what it held, and what it holds now.
pub(in crate::calls) struct PageChange {
    /// `None` for a new page.
    pub(super) before: Option<Page>,
    pub(in crate::calls) after: Page,
    /// The undo needs it as it was left; another page that changed since is left alone.
    pub(super) needed: bool,
}

/// The last split or merge.
#[derive(Default)]
pub(crate) struct SceneUndo {
    /// Random, so an old `Undo` never takes back a newer one, also after a lock.
    pub(super) name: u64,
    pub(super) changes: Vec<Change>,
    /// What was on its pages when it was done; more than that stops the undo.
    pub(super) attached: BTreeSet<[u8; 16]>,
}

/// Writes the changes of one split, merge or replacement and notes each.
pub(in crate::calls) struct Work<'a, 'b> {
    pub(in crate::calls) cx: &'a mut Ctx<'b>,
    done: Vec<Change>,
}

impl<'a, 'b> Work<'a, 'b> {
    /// Nothing written yet.
    pub(in crate::calls) const fn new(cx: &'a mut Ctx<'b>) -> Self {
        Self {
            cx,
            done: Vec::new(),
        }
    }

    /// What was written, in order.
    pub(in crate::calls) fn done(self) -> Vec<Change> {
        self.done
    }

    /// Saves a new or changed page.
    pub(in crate::calls) fn page(&mut self, mut after: Page, needed: bool) -> Result<(), ApiError> {
        let before = self.cx.state.pages.get(&after.id).cloned();
        after.meta.updated = self.cx.now;
        self.cx.put_page(after.clone())?;
        self.done.push(Change::Page(Box::new(PageChange {
            before,
            after,
            needed,
        })));
        Ok(())
    }

    /// Saves a mark with a new page or anchor.
    pub(super) fn mark(&mut self, before: Mark, mut after: Mark) -> Result<(), ApiError> {
        after.updated = self.cx.now;
        let record = MarkRecord::Live(Box::new(after.clone()));
        self.cx.put_mark(record)?;
        self.done.push(Change::Mark(Box::new((before, after))));
        Ok(())
    }

    /// Points a pin at page `to`.
    pub(super) fn pin(&mut self, pin: Pin, to: PageId) -> Result<(), ApiError> {
        let (id, from) = (pin.id, pin.page);
        put_pin(self.cx, pin, to)?;
        self.done.push(Change::Pin(id, from, to));
        Ok(())
    }

    /// Replaces page `from` by `to` in a relationship.
    pub(super) fn relation(
        &mut self,
        relation: Relation,
        from: PageId,
        to: PageId,
    ) -> Result<(), ApiError> {
        let id = relation.id;
        put_relation(self.cx, relation, from, to)?;
        self.done.push(Change::Relation(id, from, to));
        Ok(())
    }
}

/// Runs a split or merge; its reply gets the name of its undo. When a write fails, what was
/// written is taken back as far as the store allows, and the error is answered.
pub(super) fn run<T>(
    cx: &mut Ctx<'_>,
    steps: impl FnOnce(&mut Work<'_, '_>) -> Result<T, ApiError>,
) -> Result<(T, u64), ApiError> {
    let name = random_name()?;
    let mut work = Work::new(cx);
    let outcome = steps(&mut work);
    let done = work.done;
    match outcome {
        Ok(made) => {
            cx.state.scene_undo = SceneUndo {
                name,
                attached: attached(cx.state, &done),
                changes: done,
            };
            Ok((made, name))
        },
        Err(error) => {
            let _as_far_as_it_goes: Result<(), ApiError> = take_back(cx, &done);
            Err(error)
        },
    }
}

/// A random name small enough for any JSON reader.
pub(in crate::calls) fn random_name() -> Result<u64, ApiError> {
    let id: PageId = fresh()?;
    let bits = id.as_bytes().iter().take(6);
    Ok(bits.fold(0, |name, byte| (name << 8_u32) | u64::from(*byte)))
}
