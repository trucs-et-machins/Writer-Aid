//! Where the top pages of an import go: under a chosen manuscript page, or at the top level.

use std::collections::{BTreeMap, BTreeSet};

use wa_domain::{Behavior, Page, PageId, Rank};

use crate::state::State;
use crate::tree;

/// Puts the top pages (no parent among the imported ones) under `parent` (manuscript pages)
/// or at the top level, after what is there; they keep their ranks where nothing is.
/// Answers the first of them.
pub(super) fn place(state: &State, pages: &mut [Page], parent: Option<PageId>) -> Option<PageId> {
    let templates: BTreeMap<_, Behavior> = pages
        .iter()
        .filter_map(|page| page.meta.template.as_ref())
        .map(|spec| (spec.kind.clone(), spec.behavior))
        .collect();
    let mut tops: Vec<&mut Page> = pages
        .iter_mut()
        .filter(|p| p.meta.parent.is_none())
        .collect();
    tops.sort_by(|a, b| a.meta.rank.cmp(&b.meta.rank));
    let first = tops.first().map(|page| page.id);
    let mut groups: BTreeMap<Option<PageId>, Vec<&mut Page>> = BTreeMap::new();
    for page in tops {
        let behavior = templates.get(&page.meta.kind).copied();
        let behavior = behavior.unwrap_or_else(|| state.behavior(&page.meta.kind));
        let manuscript = page.meta.template.is_none() && behavior == Behavior::Manuscript;
        let target = parent.filter(|_| manuscript);
        groups.entry(target).or_default().push(page);
    }
    for (target, group) in groups {
        let here = tree::siblings(state, target, None);
        let ranks: BTreeSet<&Rank> = group.iter().map(|page| &page.meta.rank).collect();
        if here.is_empty() && ranks.len() == group.len() {
            for page in group {
                page.meta.parent = target;
            }
            continue;
        }
        let mut last = here.last().map(|page| page.meta.rank.clone());
        for page in group {
            let rank = Rank::between(last.as_ref(), None);
            page.meta.parent = target;
            page.meta.rank = rank.clone();
            last = Some(rank);
        }
    }
    first
}
