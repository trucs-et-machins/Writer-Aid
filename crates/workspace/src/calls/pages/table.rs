//! `wiki.table`: the pages of one kind with their sheet values and how many manuscript pages
//! name each, worked out in one pass over the manuscript.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::{EditableMeta, KindTable, TableRow};
use wa_domain::{KindKey, Link, Page, PageId, builtin, find_links, find_mentions, is_hidden_kind};

use crate::backlinks::{names, points_at};
use crate::calls::mentions::plain_names;
use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// How a page can be named: its id, folded names (for title links) and plain names.
struct Target {
    id: PageId,
    folded: BTreeSet<String>,
    plain: Vec<String>,
    words: Vec<Vec<String>>,
}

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
/// counts them. A scene's words are gathered once, so most names are ruled out cheaply.
fn scene_counts(state: &State, pages: &[&Page]) -> BTreeMap<PageId, u32> {
    let targets: Vec<Target> = pages.iter().map(|page| target(page)).collect();
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let mut counts = BTreeMap::new();
    for scene in order.iter().filter_map(|id| state.pages.get(id)) {
        let links = find_links(&scene.body);
        let words = word_set(&scene.body);
        for target in targets.iter().filter(|target| target.id != scene.id) {
            if names_it(&scene.body, &links, &words, target) {
                *counts.entry(target.id).or_insert(0) += 1;
            }
        }
    }
    counts
}

fn target(page: &Page) -> Target {
    let plain = plain_names(page);
    Target {
        id: page.id,
        folded: names(page),
        words: plain.iter().map(|name| words_of(name).collect()).collect(),
        plain,
    }
}

/// Whether `body` links to the target or names it in plain text.
fn names_it(body: &str, links: &[Link], words: &BTreeSet<String>, target: &Target) -> bool {
    if links
        .iter()
        .any(|link| points_at(link, target.id, &target.folded))
    {
        return true;
    }
    let maybe = target
        .words
        .iter()
        .any(|name| name.iter().all(|word| words.contains(word)));
    maybe && !find_mentions(body, &target.plain).is_empty()
}

/// The words of `text`, lowercased: a whole-word mention's words are always among them.
fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

fn word_set(body: &str) -> BTreeSet<String> {
    words_of(body).collect()
}
