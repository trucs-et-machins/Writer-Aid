//! The lens's part: the sheets a scene links to or names, matched as `page.appearances`
//! does. Only the scene's own text is read, and only for sheets with something to show.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::SheetThen;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{
    Behavior, Page, PageId, Relation, StoryCalendar, StoryDate, builtin, find_links, find_mentions,
};

use super::{Seen, fields, seen_sheet, ties};
use crate::backlinks::{names, points_at};
use crate::calls::mentions::plain_names;
use crate::state::State;
use crate::text::title_key;

/// What is true in `scene`, dated `date`, of the sheets it names: facts that change and
/// dated relationships that hold, by title.
pub(crate) fn then(
    state: &State,
    scene: &Page,
    date: &StoryDate,
    calendar: &StoryCalendar,
) -> Vec<SheetThen> {
    let seen = Seen::new(date, calendar);
    let holding = ties::holding(state, seen.days);
    let named = named_in(state, scene);
    let mut sheets: Vec<&Page> = with_something(state, &ends(holding.iter().copied()))
        .into_iter()
        .filter(|sheet| named.contains(&sheet.id))
        .collect();
    sheets.sort_by_cached_key(|sheet| title_key(sheet));
    sheets
        .into_iter()
        .map(|sheet| {
            let facts = fields(state, &sheet.meta).into_iter();
            let changing = facts.filter(|field| !field.changes.is_empty());
            seen_sheet(state, sheet, changing, &holding, seen)
        })
        .collect()
}

/// Whether `scene` is an undated scene of the binder naming a sheet that a date would show
/// more of.
pub(crate) fn wants_date(state: &State, scene: &Page) -> bool {
    let kind = &scene.meta.kind;
    let undated = scene.meta.story_date.is_none() && scene.meta.trashed.is_none();
    if !undated || kind.as_str() != builtin::SCENE {
        return false;
    }
    let sheets = with_something(state, &ends(ties::dated(state)));
    if sheets.is_empty() {
        return false;
    }
    let named = named_in(state, scene);
    sheets.iter().any(|sheet| named.contains(&sheet.id))
}

fn ends<'a>(relations: impl Iterator<Item = &'a Relation>) -> BTreeSet<PageId> {
    relations.flat_map(|it| [it.from, it.to]).collect()
}

/// Live story-bible pages, no conflict copies, with a fact that changes or among `related`.
fn with_something<'a>(state: &'a State, related: &BTreeSet<PageId>) -> Vec<&'a Page> {
    state
        .pages
        .values()
        .filter(|page| {
            let mut changes = page.meta.field_changes.values();
            changes.any(|list| !list.is_empty()) || related.contains(&page.id)
        })
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Bible)
        .filter(|page| !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG))
        .collect()
}

/// The story-bible pages the text of `scene` links to or has the title or an alias of. All
/// are matched together, so "Mira Vos" does not also name another page called "Mira".
fn named_in(state: &State, scene: &Page) -> BTreeSet<PageId> {
    let bible: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Bible)
        .collect();
    let links = find_links(&scene.body);
    let linked = bible.iter().filter(|page| {
        let folded = names(page);
        links.iter().any(|link| points_at(link, page.id, &folded))
    });
    let mut found: BTreeSet<PageId> = linked.map(|page| page.id).collect();
    let (mut owners, mut plain) = (BTreeMap::<String, Vec<PageId>>::new(), Vec::new());
    for page in &bible {
        for name in plain_names(page) {
            plain.push(name.clone());
            owners.entry(name).or_default().push(page.id);
        }
    }
    for mention in find_mentions(&scene.body, &plain) {
        let name = plain.get(mention.name);
        found.extend(name.and_then(|name| owners.get(name)).into_iter().flatten());
    }
    found
}
