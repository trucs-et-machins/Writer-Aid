//! The trashed pages, grouped: which were trashed together, and what a deletion takes.

use core::hash::{Hash as _, Hasher as _};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{Crumb, TrashEntry};
use wa_domain::{Page, PageId, SnapshotId, is_hidden_kind};

use super::parent_now;
use crate::calls::peek;
use crate::state::State;
use crate::tree::{self, Children};

/// The state with what every entry needs looked up once.
pub(super) struct Heap<'a> {
    state: &'a State,
    children: Children<'a>,
    snapshots: BTreeMap<PageId, Vec<SnapshotId>>,
}

impl<'a> Heap<'a> {
    pub(super) fn new(state: &'a State) -> Self {
        let mut snapshots: BTreeMap<PageId, Vec<SnapshotId>> = BTreeMap::new();
        for snapshot in state.snapshots.values() {
            snapshots
                .entry(snapshot.page)
                .or_default()
                .push(snapshot.id);
        }
        Self {
            state,
            children: tree::children(state),
            snapshots,
        }
    }

    /// The top page of each group trashed together.
    pub(super) fn groups(&self) -> Vec<PageId> {
        self.tops(|page, above| page.meta.trashed == above.meta.trashed)
    }

    /// The pages whose deletion, together, empties the trash.
    pub(super) fn outermost(&self) -> BTreeSet<PageId> {
        self.tops(|_, _| true).into_iter().collect()
    }

    /// Trashed pages from which every other one is reached through trashed pages that
    /// `belong` to the page above. A cycle left by sync is cut at one of its own pages.
    fn tops(&self, belong: impl Fn(&Page, &Page) -> bool) -> Vec<PageId> {
        let trashed = || {
            self.state
                .pages
                .values()
                .filter(|page| page.meta.trashed.is_some() && !is_hidden_kind(&page.meta.kind))
        };
        let joined = |page: &Page| {
            let above = page.meta.parent.and_then(|id| self.state.pages.get(&id));
            above.is_some_and(|above| above.meta.trashed.is_some() && belong(page, above))
        };
        let mut seen = BTreeSet::new();
        let mut tops = Vec::new();
        for page in trashed().filter(|page| !joined(page)).chain(trashed()) {
            if seen.contains(&page.id) {
                continue;
            }
            let (mut top, mut climbed) = (page, BTreeSet::new());
            while joined(top) && climbed.insert(top.id) {
                let above = top.meta.parent.and_then(|id| self.state.pages.get(&id));
                top = above.unwrap_or(top);
            }
            tops.push(top.id);
            seen.extend(tree::below(&self.children, top.id, |kid| {
                kid.meta.trashed.is_some() && joined(kid)
            }));
        }
        tops
    }

    /// What a restore of `page` brings back, itself first.
    pub(super) fn together(&self, page: &Page) -> Vec<PageId> {
        tree::below(&self.children, page.id, |kid| {
            kid.meta.trashed == page.meta.trashed
        })
    }

    /// What a deletion of `id` takes, itself first.
    pub(super) fn purged(&self, id: PageId) -> Vec<PageId> {
        tree::below(&self.children, id, |kid| kid.meta.trashed.is_some())
    }

    /// A page's snapshots.
    fn snapshots(&self, id: PageId) -> &[SnapshotId] {
        self.snapshots.get(&id).map_or(&[], Vec::as_slice)
    }

    /// Names the versions of `pages` and their snapshots: another text, title, trash time or
    /// snapshot gives another name. Compared only while the vault is open, never stored.
    pub(super) fn seen(&self, pages: &[PageId]) -> String {
        let mut hasher = DefaultHasher::new();
        for page in pages.iter().filter_map(|id| self.state.pages.get(id)) {
            page.id.as_bytes().hash(&mut hasher);
            page.meta.updated.millis().hash(&mut hasher);
            if let Some(trashed) = page.meta.trashed {
                trashed.millis().hash(&mut hasher);
            }
            page.meta.title.hash(&mut hasher);
            page.body.hash(&mut hasher);
            for snapshot in self.snapshots(page.id) {
                snapshot.as_bytes().hash(&mut hasher);
            }
        }
        format!("{:016x}", hasher.finish())
    }

    /// The entry of a trashed page; `None` if it is not in the trash.
    pub(super) fn entry(&self, id: PageId, outermost: bool) -> Option<TrashEntry> {
        let page = self.state.pages.get(&id)?;
        let trashed = page.meta.trashed?;
        let together = self.together(page);
        let purged = self.purged(id);
        let words = together.iter().map(|it| self.state.derived.words(*it));
        let snapshots = purged.iter().map(|it| self.snapshots(*it).len()).sum();
        let mut excerpt = peek::excerpt(self.state, &page.body);
        if excerpt.is_empty() {
            excerpt = peek::summary(page);
        }
        Some(TrashEntry {
            id,
            title: page.meta.title.clone(),
            kind: page.meta.kind.clone(),
            behavior: self.state.behavior(&page.meta.kind),
            trashed,
            crumbs: tree::ancestors(self.state, id)
                .into_iter()
                .map(|above| Crumb {
                    id: above.id,
                    title: above.meta.title.clone(),
                })
                .collect(),
            parent: parent_now(self.state, id),
            conflict: page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG),
            excerpt,
            words: words.sum(),
            with: number(together.len().saturating_sub(1)),
            purges: number(purged.len()),
            snapshots: number(snapshots),
            outermost,
            seen: self.seen(&purged),
        })
    }
}

fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
