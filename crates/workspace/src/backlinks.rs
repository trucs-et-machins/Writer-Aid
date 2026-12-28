//! Backlinks: the pages linking to a page, with the text around each link.

use std::collections::BTreeSet;

use wa_api::{Backlink, Excerpt};
use wa_domain::{
    FieldChange, FieldKey, Link, LinkTarget, Page, PageId, StoryCalendar, find_links, in_order,
};

use crate::calls::facts::{label, links_to};
use crate::calls::story::calendar;
use crate::state::State;
use crate::text::{fold, head, replace_links, tail, title_key};

/// Characters of context kept before a link.
const BEFORE: usize = 60;
/// Characters of context kept after a link.
const AFTER: usize = 100;

/// Pages not in the trash linking to `target` by body link or link field, in title order.
pub(crate) fn of(state: &State, target: &Page) -> Vec<Backlink> {
    let names = names(target);
    let calendar = calendar(state);
    let mut sources: Vec<&Page> = state
        .derived
        .sources(target.id, &names)
        .into_iter()
        .filter(|id| *id != target.id)
        .filter_map(|id| state.pages.get(&id))
        .filter(|page| page.meta.trashed.is_none())
        .collect();
    sources.sort_by_cached_key(|page| title_key(page));
    sources
        .into_iter()
        .map(|source| Backlink {
            from: state.summary(source),
            context: context(state, source, target.id, &names, &calendar),
        })
        .collect()
}

/// The folded title and aliases by which a title link reaches `page`.
pub(crate) fn names(page: &Page) -> BTreeSet<String> {
    core::iter::once(&page.meta.title)
        .chain(&page.meta.aliases)
        .map(|name| fold(name))
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether `link` leads to `target`, by id or by one of its folded `names`.
pub(crate) fn points_at(link: &Link, target: PageId, names: &BTreeSet<String>) -> bool {
    match &link.target {
        LinkTarget::Page(id) => *id == target,
        LinkTarget::Title(title) => names.contains(&fold(title)),
    }
}

fn context(
    state: &State,
    source: &Page,
    target: PageId,
    names: &BTreeSet<String>,
    calendar: &StoryCalendar,
) -> String {
    let body = source.body.as_str();
    match find_links(body)
        .into_iter()
        .find(|link| points_at(link, target, names))
    {
        Some(link) => around(state, body, &link),
        None => field_label(state, source, target, calendar),
    }
}

/// The line holding `link`, links shown as text, trimmed to a window around it.
fn around(state: &State, body: &str, link: &Link) -> String {
    let shown = excerpt(state, body, link.start, link.end);
    format!("{}{}{}", shown.before, shown.found, shown.after)
}

/// The line holding `start..end` of `body`, links shown as text, cut to a window around it.
pub(crate) fn excerpt(state: &State, body: &str, start: usize, end: usize) -> Excerpt {
    let from = body
        .get(..start)
        .and_then(|text| text.rfind('\n'))
        .map_or(0, |at| at + 1);
    let to = body
        .get(end..)
        .and_then(|text| text.find('\n'))
        .map_or(body.len(), |at| end + at);
    let part = |low: usize, high: usize| body.get(low..high).unwrap_or_default();
    shown(
        state,
        [part(from, start), part(start, end), part(end, to)],
        BEFORE,
    )
}

/// An excerpt from raw `[before, found, after]` text: links shown as text, `before` cut to
/// its last `keep` characters and `after` to a window.
pub(crate) fn shown(state: &State, [before, found, after]: [&str; 3], keep: usize) -> Excerpt {
    let show = |link: &Link| visible(state, link);
    Excerpt {
        before: tail(replace_links(before, show).trim_start(), keep),
        found: replace_links(found, show),
        after: head(replace_links(after, show).trim_end(), AFTER),
    }
}

/// What a link shows in the editor: its label, else the target's title.
pub(crate) fn visible(state: &State, link: &Link) -> String {
    match (&link.label, &link.target) {
        (Some(label), _) => label.clone(),
        (None, LinkTarget::Page(id)) => state
            .pages
            .get(id)
            .map_or_else(String::new, |page| page.meta.title.clone()),
        (None, LinkTarget::Title(title)) => title.clone(),
    }
}

/// The first sheet field of `source` linking to `target`: by its start value, else by a
/// change ("Home, from 14 Thaw 312"), else as the scene of one ("Eyes, changes here").
fn field_label(state: &State, source: &Page, target: PageId, calendar: &StoryCalendar) -> String {
    let meta = &source.meta;
    let name = |key: &FieldKey| label(state, &meta.kind, key);
    let start = meta.fields.iter().find(|(_, it)| links_to(it, target));
    if let Some((key, _)) = start {
        return name(key);
    }
    let changes = || {
        let all = meta.field_changes.iter();
        all.flat_map(|(key, list)| in_order(list).into_iter().map(move |it| (key, it)))
    };
    let linked = |it: &FieldChange| it.value.as_ref().is_some_and(|it| links_to(it, target));
    if let Some((key, change)) = changes().find(|(_, change)| linked(change)) {
        return format!("{}, from {}", name(key), change.from.name(calendar));
    }
    changes()
        .find(|(_, change)| change.scene == Some(target))
        .map_or_else(String::new, |(key, _)| {
            format!("{}, changes here", name(key))
        })
}
