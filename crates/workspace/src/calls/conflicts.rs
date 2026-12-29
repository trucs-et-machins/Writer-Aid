//! `conflict.list`: every open conflict the writer can settle, one item each. The sync
//! panel, the desk card and the status count all read this one list.

use wa_api::Conflict;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Mark, MarkRecord, Page, Relation};

use super::reading::is_trashed;
use crate::pins::shown;
use crate::state::State;
use crate::workspace::Workspace;

impl<S> Workspace<S> {
    /// Every open conflict the writer can settle, one item each (`conflict.list`).
    pub fn conflicts(&self) -> Vec<Conflict> {
        list(&self.state)
    }
}

/// Every open conflict, in the order the panel lists them: pages, relationships, reading
/// marks, setups and payoffs, then pins. Each group is sorted by its title.
pub(crate) fn list(state: &State) -> Vec<Conflict> {
    let mut items = pages(state);
    items.extend(relations(state));
    items.extend(marks(state));
    items.extend(pins(state));
    items
}

/// Sorts `found` by title and drops the titles.
fn sorted(mut found: Vec<(String, Conflict)>) -> Vec<Conflict> {
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found.into_iter().map(|(_, item)| item).collect()
}

/// Live pages tagged as conflict copies, not in the trash.
fn pages(state: &State) -> Vec<Conflict> {
    let is_copy = |page: &&Page| {
        page.meta.trashed.is_none() && page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
    };
    let found = state
        .pages
        .values()
        .filter(is_copy)
        .map(|page| {
            let title = page.meta.title.clone();
            let item = Conflict::Page {
                id: page.id,
                title: title.clone(),
            };
            (title, item)
        })
        .collect();
    sorted(found)
}

/// Relationship copies, shown on an end that can be opened. One with an end trashed itself
/// is not shown anywhere, so it is not listed (the rule of `relation.list`).
fn relations(state: &State) -> Vec<Conflict> {
    let found = state
        .relations
        .values()
        .filter(|relation| relation.conflict)
        .filter_map(|relation| relation_item(state, relation))
        .collect();
    sorted(found)
}

/// The item of one relationship copy, if a screen shows it.
fn relation_item(state: &State, relation: &Relation) -> Option<(String, Conflict)> {
    let ends: Vec<&Page> = [relation.from, relation.to]
        .iter()
        .filter_map(|id| state.pages.get(id))
        .collect();
    if ends.iter().any(|page| page.meta.trashed.is_some()) {
        return None;
    }
    let page = *ends.iter().find(|page| !is_trashed(state, page))?;
    let label = if page.id == relation.from {
        relation.label.clone()
    } else {
        relation.back.clone()
    };
    let title = page.meta.title.clone();
    let item = Conflict::Relation {
        id: relation.id,
        page: page.id,
        page_title: title.clone(),
        label,
    };
    Some((title, item))
}

/// Reading marks and setups or payoffs kept as conflicts, not done. A reading mark whose
/// page is gone is still listed (the revision queue shows it); a story mark is not, as the
/// ledger cannot show it.
fn marks(state: &State) -> Vec<Conflict> {
    let found = state
        .marks
        .values()
        .filter_map(|record| match record {
            MarkRecord::Live(mark) if mark.conflict && mark.done.is_none() => {
                mark_item(state, mark)
            },
            MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
        })
        .collect();
    sorted(found)
}

/// The item of one conflicting mark, if a screen shows it.
fn mark_item(state: &State, mark: &Mark) -> Option<(String, Conflict)> {
    let page_title = match state.pages.get(&mark.page) {
        Some(page) if is_trashed(state, page) => return None,
        Some(page) => page.meta.title.clone(),
        None if mark.kind.is_story() => return None,
        None => String::new(),
    };
    let quote = mark.anchor.quote.clone();
    let found = state
        .pages
        .get(&mark.page)
        .is_some_and(|page| mark.anchor.locate(&page.body).is_some());
    let item = if mark.kind.is_story() {
        Conflict::StoryMark {
            id: mark.id,
            page: mark.page,
            page_title: page_title.clone(),
            quote,
            found,
        }
    } else {
        Conflict::Mark {
            id: mark.id,
            page: mark.page,
            page_title: page_title.clone(),
            quote,
        }
    };
    Some((page_title, item))
}

/// Pin copies on a map that is here, shown (their page is not in the trash).
fn pins(state: &State) -> Vec<Conflict> {
    let found = state
        .pins
        .all()
        .filter(|pin| pin.conflict && shown(state, pin))
        .map(|pin| {
            let map_title = state
                .pages
                .get(&pin.map)
                .map_or_else(String::new, |map| map.meta.title.clone());
            let item = Conflict::Pin {
                id: pin.id,
                map: pin.map,
                map_title: map_title.clone(),
                label: pin.label.clone(),
            };
            (map_title, item)
        })
        .collect();
    sorted(found)
}
