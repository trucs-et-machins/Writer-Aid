//! The whole vault as a graph: which pages are dots, and which lines join them.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Behavior, Page, PageId, builtin, is_hidden_kind};

use crate::backlinks::names;
use crate::state::State;
use crate::text::title_key;

/// Every page worth a dot, in title order, and the lines between them.
pub(super) struct Whole<'a> {
    /// The pages; a dot's number is its place here.
    pub(super) pages: Vec<&'a Page>,
    /// Lines by their two ends (smaller first); true when a relationship joins them.
    pub(super) lines: BTreeMap<(usize, usize), bool>,
    /// The dots each dot is joined to.
    pub(super) near: Vec<BTreeSet<usize>>,
}

/// Live pages but templates, captures, the calendar, hidden kinds and conflict copies;
/// lines for `[[links]]`, link fields and relationships, both ways as one.
pub(super) fn whole(state: &State) -> Whole<'_> {
    let mut pages: Vec<&Page> = state.pages.values().filter(|p| shown(state, p)).collect();
    pages.sort_by_cached_key(|page| title_key(page));
    let at: BTreeMap<PageId, usize> = pages.iter().enumerate().map(|(n, p)| (p.id, n)).collect();
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (n, page) in pages.iter().enumerate() {
        for name in names(page) {
            by_name.entry(name).or_default().push(n);
        }
    }
    let mut lines = BTreeMap::new();
    for (source, ids, titles) in state.derived.outgoing() {
        let Some(from) = at.get(&source) else {
            continue;
        };
        let by_id = ids.iter().filter_map(|id| at.get(id).copied());
        let by_title = titles
            .iter()
            .filter_map(|t| by_name.get(t))
            .flatten()
            .copied();
        for to in by_id.chain(by_title) {
            join(&mut lines, *from, to, false);
        }
    }
    for relation in state.relations.values() {
        if let (Some(from), Some(to)) = (at.get(&relation.from), at.get(&relation.to)) {
            join(&mut lines, *from, *to, true);
        }
    }
    let mut near = vec![BTreeSet::new(); pages.len()];
    for (a, b) in lines.keys() {
        for (one, other) in [(a, b), (b, a)] {
            if let Some(set) = near.get_mut(*one) {
                set.insert(*other);
            }
        }
    }
    Whole { pages, lines, near }
}

/// Links away from `start` for every dot within `limit` (any distance when `None`).
pub(super) fn distances(
    near: &[BTreeSet<usize>],
    start: usize,
    limit: Option<u8>,
) -> Vec<Option<u8>> {
    let mut found = vec![None; near.len()];
    let mut queue = VecDeque::new();
    if let Some(slot) = found.get_mut(start) {
        *slot = Some(0_u8);
        queue.push_back((start, 0_u8));
    }
    while let Some((dot, hop)) = queue.pop_front() {
        if limit.is_some_and(|limit| hop >= limit) {
            continue;
        }
        let next = hop.saturating_add(1);
        for other in near.get(dot).into_iter().flatten() {
            if let Some(slot) = found.get_mut(*other).filter(|slot| slot.is_none()) {
                *slot = Some(next);
                queue.push_back((*other, next));
            }
        }
    }
    found
}

fn join(lines: &mut BTreeMap<(usize, usize), bool>, a: usize, b: usize, relation: bool) {
    if a != b {
        let kept = lines.entry((a.min(b), a.max(b))).or_insert(false);
        *kept |= relation;
    }
}

fn shown(state: &State, page: &Page) -> bool {
    let kind = &page.meta.kind;
    page.meta.trashed.is_none()
        && page.meta.template.is_none()
        && !is_hidden_kind(kind)
        && kind.as_str() != builtin::CALENDAR
        && !matches!(state.behavior(kind), Behavior::Capture | Behavior::Template)
        && !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::distances;

    /// 0 – 1 – 2 – 3, and 4 alone.
    fn chain() -> Vec<BTreeSet<usize>> {
        vec![
            BTreeSet::from([1]),
            BTreeSet::from([0, 2]),
            BTreeSet::from([1, 3]),
            BTreeSet::from([2]),
            BTreeSet::new(),
        ]
    }

    #[test]
    fn hops_stop_at_the_limit() {
        let found = distances(&chain(), 0, Some(2));
        assert_eq!(
            found,
            vec![Some(0), Some(1), Some(2), None, None],
            "two hops"
        );
        let one = distances(&chain(), 1, Some(1));
        assert_eq!(
            one,
            vec![Some(1), Some(0), Some(1), None, None],
            "neighbours"
        );
    }

    #[test]
    fn no_limit_reaches_the_whole_component_only() {
        let found = distances(&chain(), 3, None);
        assert_eq!(found, vec![Some(3), Some(2), Some(1), Some(0), None], "all");
    }
}
