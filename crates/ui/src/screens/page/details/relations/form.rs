//! The relationship form, seen from the page on screen: pure state, no view.
//!
//! The writer fills in the other page, what it is to this page (`role`) and what this
//! page is to it (`reverse`). A stored relationship keeps its own direction: this page may
//! be either end.

use wa_api::{RelationDraft, RelationRow};
use wa_domain::{PageId, RELATION_PAIRS, RelationId};

use crate::state::lock;

/// What the form holds while the writer edits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Form {
    /// The relationship being changed, or none for a new one.
    pub id: Option<RelationId>,
    /// The relationship as the writer first saw it, for a change.
    pub base: Option<RelationDraft>,
    /// The page on screen.
    pub page: Option<PageId>,
    /// The page at the other end, once picked.
    pub other: Option<PageId>,
    /// What the other page is to this one, such as "sister of".
    pub role: String,
    /// What this page is to the other one.
    pub reverse: String,
    /// A free note.
    pub note: String,
    /// The first story day it holds, if known.
    pub start: Option<i64>,
    /// The last story day it holds, if known.
    pub end: Option<i64>,
}

impl Form {
    /// A new relationship of `page`.
    pub fn new(page: PageId) -> Self {
        Self {
            page: Some(page),
            ..Self::default()
        }
    }

    /// A change to the relationship `row` of `page`.
    pub fn edit(page: PageId, row: &RelationRow) -> Self {
        let draft = &row.draft;
        let (role, reverse) = if draft.to == Some(page) {
            (draft.label.clone(), draft.back.clone())
        } else {
            (draft.back.clone(), draft.label.clone())
        };
        Self {
            id: Some(row.id),
            base: Some(draft.clone()),
            page: Some(page),
            other: Some(row.other),
            role,
            reverse,
            note: draft.note.clone(),
            start: draft.start,
            end: draft.end,
        }
    }

    /// Fills in a ready-made pair: the other page is `role` to this one.
    pub fn choose(&mut self, role: &str) {
        if let Some(reverse) = reverse_of(role) {
            role.clone_into(&mut self.role);
            reverse.clone_into(&mut self.reverse);
        }
    }

    /// What the writer typed since the form opened: labels of their own, and the note.
    pub fn unsent(&self) -> Option<String> {
        let base = self.base.as_ref();
        let known = |label: &str| {
            let stored = base.is_some_and(|base| base.label == label || base.back == label);
            stored || reverse_of(label).is_some()
        };
        let labels = [&self.role, &self.reverse].into_iter();
        let note = lock::changed(&self.note, base.map_or("", |base| base.note.as_str()));
        let typed: Vec<String> = labels
            .filter(|label| !label.trim().is_empty() && !known(label))
            .cloned()
            .chain(note)
            .collect();
        (!typed.is_empty()).then(|| typed.join("\n"))
    }

    fn days_changed(&self) -> bool {
        let base = self.base.as_ref();
        base.is_none_or(|base| (base.start, base.end) != (self.start, self.end))
    }

    fn ends_early(&self) -> bool {
        self.start
            .zip(self.end)
            .is_some_and(|(start, end)| end < start)
    }

    /// Why it cannot be saved yet, in plain words; `None` when it can.
    pub fn problem(&self) -> Option<&'static str> {
        if self.other.is_none() {
            Some("Pick the other page.")
        } else if self.other == self.page {
            Some("A page cannot relate to itself.")
        } else if self.role.trim().is_empty() || self.reverse.trim().is_empty() {
            Some("Say how they relate, both ways.")
        } else if self.days_changed() && self.ends_early() {
            Some("It cannot end before it begins.")
        } else {
            None
        }
    }

    /// The relationship to save, in its stored direction: a new one goes from the other
    /// page to this one.
    pub fn draft(&self) -> RelationDraft {
        let this_is_to = self.base.as_ref().is_none_or(|base| base.to == self.page);
        let (from, to, label, back) = if this_is_to {
            (self.other, self.page, &self.role, &self.reverse)
        } else {
            (self.page, self.other, &self.reverse, &self.role)
        };
        RelationDraft {
            from,
            to,
            label: label.trim().to_owned(),
            back: back.trim().to_owned(),
            note: self.note.clone(),
            start: self.start,
            end: self.end,
        }
    }
}

/// Every ready-made label, each direction once, in the order of [`RELATION_PAIRS`].
pub fn choices() -> Vec<&'static str> {
    let mut all = Vec::new();
    for pair in RELATION_PAIRS {
        for label in <[&str; 2]>::from(pair) {
            if !all.contains(&label) {
                all.push(label);
            }
        }
    }
    all
}

/// The label that answers `role` in a ready-made pair.
fn reverse_of(role: &str) -> Option<&'static str> {
    RELATION_PAIRS.iter().find_map(|(one, other)| {
        if *one == role {
            Some(*other)
        } else {
            (*other == role).then_some(*one)
        }
    })
}

#[cfg(test)]
mod tests;
