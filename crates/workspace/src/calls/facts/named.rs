//! The lens's part: the sheets a scene links to or names, matched as `page.appearances`
//! does. Only the scene's own text is read, and only for sheets with something to show.

use std::collections::BTreeSet;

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
    let mut sheets: Vec<&Page> = with_something(state, &ends(holding.iter().copied()))
        .into_iter()
        .filter(|sheet| names_sheet(scene, sheet))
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
    scene.meta.story_date.is_none()
        && scene.meta.trashed.is_none()
        && kind.as_str() == builtin::SCENE
        && state.behavior(kind) == Behavior::Manuscript
        && with_something(state, &ends(ties::dated(state)))
            .into_iter()
            .any(|sheet| names_sheet(scene, sheet))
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

/// Whether the text of `scene` links to `sheet` or has its title or an alias.
fn names_sheet(scene: &Page, sheet: &Page) -> bool {
    let folded = names(sheet);
    find_links(&scene.body)
        .iter()
        .any(|link| points_at(link, sheet.id, &folded))
        || !find_mentions(&scene.body, &plain_names(sheet)).is_empty()
}
