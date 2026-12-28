//! Links to a page that was merged into another: they lead to the page that stays, and read
//! as before.

use core::ops::Range;

use wa_domain::{
    FieldChanges, FieldValue, Link, LinkTarget, Page, PageId, find_links, link_markup,
};

use super::is_copy;
use crate::backlinks::names;
use crate::state::State;
use crate::text::fold;

/// The page that goes, the page that stays, and how links reach the first.
pub(super) struct Redirect {
    from: PageId,
    to: PageId,
    title: String,
    /// Its folded title, if `[[Title]]` links reach it and no other page.
    name: Option<String>,
    /// The first and last day of the page that stays, once merged.
    days: Option<(i64, i64)>,
}

/// A text with its links changed, and where: each old byte range with its new length.
pub(super) struct Relinked {
    pub(super) body: String,
    edits: Vec<(Range<usize>, usize)>,
}

impl Redirect {
    /// Links to `from` will lead to `to`.
    pub(super) fn new(state: &State, from: &Page, to: &Page) -> Self {
        let title = fold(&from.meta.title);
        let shared = state
            .pages
            .values()
            .filter(|page| page.id != from.id && page.meta.trashed.is_none())
            .any(|page| names(page).contains(&title));
        Self {
            from: from.id,
            to: to.id,
            title: from.meta.title.clone(),
            name: Some(title).filter(|title| !title.is_empty() && !shared),
            days: (to.meta.story_date.as_ref())
                .or(from.meta.story_date.as_ref())
                .map(|date| (date.start.day, date.last_day())),
        }
    }

    /// The other pages to change, also in the trash: they may come back. Not conflict copies,
    /// which must stay exactly the version they keep.
    pub(super) fn sources(&self, state: &State) -> Vec<PageId> {
        let names = self.name.iter().cloned().collect();
        let found = state.derived.sources(self.from, &names);
        found
            .into_iter()
            .filter(|id| *id != self.from && *id != self.to)
            .filter(|id| state.pages.get(id).is_some_and(|page| !is_copy(page)))
            .collect()
    }

    /// `body` with its links changed.
    pub(super) fn body(&self, body: &str) -> Relinked {
        let mut out = String::with_capacity(body.len());
        let mut edits = Vec::new();
        let mut done = 0;
        for link in find_links(body) {
            let Some(shown) = self.shown(&link) else {
                continue;
            };
            let whole = body.get(link.start..link.end).unwrap_or_default();
            let markup = match whole.split_once('|').filter(|_| link.label.is_some()) {
                Some((_, label)) => format!("[[@{}|{label}", self.to),
                None => link_markup(self.to, Some(shown)),
            };
            out.push_str(body.get(done..link.start).unwrap_or_default());
            out.push_str(&markup);
            done = link.end;
            edits.push((link.start..link.end, markup.len()));
        }
        out.push_str(body.get(done..).unwrap_or_default());
        Relinked { body: out, edits }
    }

    /// What `link` shows without a label, if it leads to the page that goes.
    fn shown<'a>(&'a self, link: &'a Link) -> Option<&'a str> {
        match &link.target {
            LinkTarget::Page(id) if *id == self.from => Some(&self.title),
            LinkTarget::Title(title) if self.name.as_ref() == Some(&fold(title)) => Some(title),
            LinkTarget::Page(_) | LinkTarget::Title(_) => None,
        }
    }

    /// A sheet value with its links changed, each page named once.
    pub(super) fn field(&self, value: &FieldValue) -> FieldValue {
        match value {
            FieldValue::Link(id) => FieldValue::Link(self.id(*id)),
            FieldValue::Links(ids) => {
                let mut kept = Vec::with_capacity(ids.len());
                for id in ids.iter().map(|id| self.id(*id)) {
                    if !kept.contains(&id) {
                        kept.push(id);
                    }
                }
                FieldValue::Links(kept)
            },
            FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => value.clone(),
        }
    }

    /// Facts by story date with their links changed. A change that names the page that goes
    /// as its scene names the other one only if that covers its day; its date stays.
    pub(super) fn changes(&self, fields: &mut FieldChanges) {
        for change in fields.values_mut().flatten() {
            change.value = change.value.as_ref().map(|value| self.field(value));
            if change.scene == Some(self.from) {
                let day = change.from.day;
                let covered = self
                    .days
                    .is_some_and(|(first, last)| (first..=last).contains(&day));
                change.scene = covered.then_some(self.to);
            }
        }
    }

    fn id(&self, id: PageId) -> PageId {
        if id == self.from { self.to } else { id }
    }
}

impl Relinked {
    /// Where a passage of the old text is in the new one; a cut link counts whole.
    pub(super) fn range(&self, old: &Range<usize>) -> Range<usize> {
        self.at(old.start, false)..self.at(old.end, true)
    }

    fn at(&self, old: usize, is_end: bool) -> usize {
        let (mut added, mut removed) = (0, 0);
        for (edit, len) in &self.edits {
            if edit.end <= old {
                added += len;
                removed += edit.len();
            } else if edit.start < old {
                let inside = if is_end { *len } else { 0 };
                return (edit.start + added + inside).saturating_sub(removed);
            }
        }
        (old + added).saturating_sub(removed)
    }
}
