//! The trashed pages, grouped: which were trashed together, and what a deletion takes.

use core::cmp::Reverse;
use core::hash::{Hash as _, Hasher as _};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;

use serde::Serialize;
use wa_api::saving::CONFLICT_TAG;
use wa_api::{Crumb, Goes, TrashEntry};
use wa_domain::{MarkRecord, Page, PageId, SnapshotId, is_hidden_kind};

use super::notes::months;
use super::parent_now;
use crate::calls::organize::holds_needed_template;
use crate::calls::peek;
use crate::state::State;
use crate::tree::{self, Children};

/// The state with what every entry needs looked up once.
pub(super) struct Heap<'a> {
    state: &'a State,
    children: Children<'a>,
    snapshots: BTreeMap<PageId, Vec<SnapshotId>>,
    /// The marks, relationships and pins of each page, as JSON.
    attached: BTreeMap<PageId, Vec<String>>,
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
            attached: attached(state),
        }
    }

    /// The top page of each group trashed together: every trashed page is reached from one of
    /// them through pages trashed at the same time. A cycle left by sync is cut at one of its
    /// own pages.
    pub(super) fn groups(&self) -> Vec<PageId> {
        let trashed = || {
            self.state
                .pages
                .values()
                .filter(|page| page.meta.trashed.is_some() && !is_hidden_kind(&page.meta.kind))
        };
        let above = |page: &Page| {
            let parent = page.meta.parent.and_then(|id| self.state.pages.get(&id));
            parent.filter(|parent| parent.meta.trashed == page.meta.trashed)
        };
        let mut seen = BTreeSet::new();
        let mut tops = Vec::new();
        for page in trashed()
            .filter(|page| above(page).is_none())
            .chain(trashed())
        {
            if seen.contains(&page.id) {
                continue;
            }
            let (mut top, mut climbed) = (page, BTreeSet::new());
            while let Some(parent) = above(top).filter(|_| climbed.insert(top.id)) {
                top = parent;
            }
            tops.push(top.id);
            seen.extend(self.together(top));
        }
        tops
    }

    /// The entries whose deletion, together, empties the trash, each page deleted once. The
    /// one that takes most goes first: it is above the others, or on the cycle they hang from.
    pub(super) fn outermost(&self) -> BTreeSet<PageId> {
        let mut entries: Vec<(PageId, Vec<PageId>)> = self
            .groups()
            .into_iter()
            .map(|id| (id, self.purged(id)))
            .collect();
        entries.sort_by_key(|(id, purged)| (Reverse(purged.len()), *id));
        let (mut covered, mut chosen) = (BTreeSet::new(), BTreeSet::new());
        for (id, purged) in entries {
            if !covered.contains(&id) {
                chosen.insert(id);
                covered.extend(purged);
            }
        }
        chosen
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

    /// Names all a deletion of `pages` takes: anything changed on them, or on a snapshot,
    /// mark, relationship or pin of theirs, gives another name. Never stored.
    pub(super) fn seen(&self, pages: &[PageId]) -> String {
        let mut hasher = DefaultHasher::new();
        for page in pages.iter().filter_map(|id| self.state.pages.get(id)) {
            json(page).hash(&mut hasher);
            self.snapshots(page.id).hash(&mut hasher);
            self.attached.get(&page.id).hash(&mut hasher);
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
        let mut excerpt = page
            .meta
            .calendar
            .as_ref()
            .map_or_else(|| peek::excerpt(self.state, &page.body), months);
        if excerpt.is_empty() {
            excerpt = peek::summary(self.state, page);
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
            goes: if holds_needed_template(self.state, &purged) {
                Goes::NotYet
            } else if outermost {
                Goes::Itself
            } else {
                Goes::WithAnother
            },
            seen: self.seen(&purged),
        })
    }
}

/// The live marks, the relationships and the pins of every page.
fn attached(state: &State) -> BTreeMap<PageId, Vec<String>> {
    let marks = state.marks.values().filter_map(|record| match record {
        MarkRecord::Live(mark) => Some((mark.page, json(mark))),
        MarkRecord::Gone(_) => None,
    });
    let relations = state.relations.values();
    let relations = relations.flat_map(|it| [it.from, it.to].map(|end| (end, json(it))));
    let pins = state.pins.all();
    let pins = pins.flat_map(|it| [it.map, it.page].map(|end| (end, json(it))));
    let mut found: BTreeMap<PageId, Vec<String>> = BTreeMap::new();
    for (page, record) in marks.chain(relations).chain(pins) {
        found.entry(page).or_default().push(record);
    }
    found
}

fn json(record: &impl Serialize) -> String {
    serde_json::to_string(record).unwrap_or_default()
}

fn number(count: usize) -> u32 {
    u32::try_from(count).unwrap_or(u32::MAX)
}
