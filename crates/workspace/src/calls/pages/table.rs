//! `wiki.table`: the pages of one kind with their sheet values and how many manuscript pages
//! name each, worked out in one pass over the manuscript.

use std::collections::BTreeMap;

use wa_api::{EditableMeta, KindTable, TableRow};
use wa_domain::{KindKey, Page, PageId, builtin, is_hidden_kind};

use crate::calls::mentions::{Scanned, Target, spots};
use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// Every page of `kind`, trashed ones included, by title; hidden kinds have none.
pub(crate) fn table(state: &State, kind: &KindKey) -> KindTable {
    if is_hidden_kind(kind) || kind.as_str() == builtin::CALENDAR {
        return KindTable::default();
    }
    let mut pages: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.kind == *kind)
        .collect();
    pages.sort_by_cached_key(|page| title_key(page));
    let scenes = scene_counts(state, &pages);
    KindTable {
        fields: state
            .spec(kind)
            .map_or_else(Vec::new, |spec| spec.fields.clone()),
        rows: pages
            .into_iter()
            .map(|page| TableRow {
                id: page.id,
                meta: EditableMeta::of(&page.meta),
                updated: page.meta.updated,
                scenes: scenes.get(&page.id).copied().unwrap_or(0),
                trashed: page.meta.trashed.is_some(),
            })
            .collect(),
    }
}

/// For each page, the manuscript pages naming it by link or by name, as `page.appearances`
/// counts them. A scene is read once for all the pages.
fn scene_counts(state: &State, pages: &[&Page]) -> BTreeMap<PageId, u32> {
    let targets: Vec<Target> = pages.iter().map(|page| Target::of(page)).collect();
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let mut counts = BTreeMap::new();
    for scene in order.iter().filter_map(|id| state.pages.get(id)) {
        let text = Scanned::of(&scene.body);
        for target in targets.iter().filter(|target| target.id != scene.id) {
            if !spots(&text, target).is_empty() {
                *counts.entry(target.id).or_insert(0) += 1;
            }
        }
    }
    counts
}
