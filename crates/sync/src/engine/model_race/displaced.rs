//! The texts a late write wrote over: the only ones that may be missing on the remote,
//! only while a device holds them, and only until the end.

use std::collections::BTreeSet;

use super::super::model_texts::{Edits, Placed};

/// Texts written over by a late write, until the remote has them again.
#[derive(Debug, Default)]
pub(super) struct Displaced(BTreeSet<Placed>);

impl Displaced {
    pub(super) fn add(&mut self, text: Placed) {
        self.0.insert(text);
    }

    /// These texts and those of `published`.
    pub(super) fn and(&self, published: &BTreeSet<Placed>) -> BTreeSet<Placed> {
        self.0.union(published).cloned().collect()
    }

    /// One of these texts that is neither in `left` nor rightly replaced.
    pub(super) fn lost(&self, edits: &Edits, left: &BTreeSet<Placed>) -> Option<&Placed> {
        edits.lost(&self.0, left)
    }

    /// Between two rounds, a text that is on the remote again is not excused any more.
    pub(super) fn came_back(&mut self, edits: &Edits, published: &BTreeSet<Placed>) {
        self.0.retain(|it| !is_safe(edits, it, published));
    }

    /// Losses destroy what they destroy, also of these texts.
    pub(super) fn destroyed(&mut self, edits: &Edits, left: &BTreeSet<Placed>) {
        self.0.retain(|it| is_safe(edits, it, left));
    }

    /// A writer may have replaced the last copy of a text at another place than its own.
    /// From then on it is that copy, so also what replaced it, that has to come back.
    pub(super) fn follow(
        &mut self,
        edits: &Edits,
        before: &BTreeSet<Placed>,
        now: &BTreeSet<Placed>,
    ) {
        while let Some(text) = edits.lost(&self.0, now).cloned() {
            let heirs = edits.heirs(&text);
            let copies = before.iter().filter(|(_, it)| heirs.contains(it));
            let copies: Vec<_> = copies.filter(|it| **it != text).cloned().collect();
            if copies.is_empty() {
                return;
            }
            self.0.remove(&text);
            self.0.extend(copies);
        }
    }
}

fn is_safe(edits: &Edits, text: &Placed, left: &BTreeSet<Placed>) -> bool {
    edits.lost(&BTreeSet::from([text.clone()]), left).is_none()
}
