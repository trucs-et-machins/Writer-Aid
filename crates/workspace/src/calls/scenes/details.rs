//! What a merge makes of two pages' details, and the title of the second half of a split.

use std::collections::BTreeSet;

use wa_domain::{FieldChange, FieldValue, Page, PageId, PageMeta};

use super::relink::Redirect;
use crate::backlinks::names;
use crate::state::State;
use crate::text::fold;

/// The details of `kept` with those of `gone` added, links changed by `redirect`, and
/// whether both had a value for something only one fits in (`kept`'s stays).
pub(super) fn join(kept: &Page, gone: &Page, redirect: &Redirect) -> (PageMeta, bool) {
    let mut meta = kept.meta.clone();
    let other = &gone.meta;
    if meta.title.trim().is_empty() {
        meta.title.clone_from(&other.title);
    }
    meta.status = match (meta.status, other.status) {
        (Some(ours), Some(theirs)) => Some(ours.min(theirs)),
        (ours, theirs) => ours.or(theirs),
    };
    meta.synopsis = synopsis(&meta.synopsis, &other.synopsis);
    add(&mut meta.tags, &other.tags);
    add(&mut meta.aliases, &other.aliases);
    let mut differing = facts(&mut meta, other, redirect);
    meta.fields.retain(|_, value| keep_others(value, kept.id));
    match (&meta.story_date, &other.story_date) {
        (Some(ours), Some(theirs)) => differing |= ours != theirs,
        (None, Some(theirs)) => meta.story_date = Some(theirs.clone()),
        (_, None) => {},
    }
    (meta, differing)
}

/// Adds the sheet of `other`, links changed. A field with changes by story date stays whole:
/// it is taken only where this sheet has none. Answers whether some of `other` was left out.
fn facts(meta: &mut PageMeta, other: &PageMeta, redirect: &Redirect) -> bool {
    let mut differing = false;
    for value in meta.fields.values_mut() {
        *value = redirect.field(value);
    }
    redirect.changes(&mut meta.field_changes);
    let mut added = other.field_changes.clone();
    redirect.changes(&mut added);
    let keys: BTreeSet<_> = other.fields.keys().chain(added.keys()).collect();
    for key in keys {
        let theirs = other.fields.get(key).map(|value| redirect.field(value));
        let theirs = theirs.filter(|value| !is_blank(value));
        let (ours, later) = (meta.fields.get_mut(key), added.get(key));
        let held = meta.field_changes.get(key);
        match (ours, theirs) {
            (Some(FieldValue::Links(ours)), Some(FieldValue::Links(more)))
                if held.is_none() && later.is_none() =>
            {
                add(ours, &more);
            },
            (Some(ours), theirs) if held.is_some() || !is_blank(ours) => {
                differing |=
                    theirs.is_some_and(|theirs| *ours != theirs) || later_differs(held, later);
            },
            (None, theirs) if held.is_some() => {
                differing |= theirs.is_some() || later_differs(held, later);
            },
            (_, theirs) => {
                if let Some(theirs) = theirs {
                    meta.fields.insert(key.clone(), theirs);
                }
                if let Some(later) = later {
                    meta.field_changes.insert(key.clone(), later.clone());
                }
            },
        }
    }
    differing
}

/// Whether the other sheet has changes this one does not.
fn later_differs(ours: Option<&Vec<FieldChange>>, theirs: Option<&Vec<FieldChange>>) -> bool {
    theirs.is_some_and(|theirs| ours != Some(theirs))
}

/// Takes links to `page` itself out of its sheet; false if nothing is left of the value.
fn keep_others(value: &mut FieldValue, page: PageId) -> bool {
    match value {
        FieldValue::Link(id) => *id != page,
        FieldValue::Links(ids) => {
            ids.retain(|id| *id != page);
            true
        },
        FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => true,
    }
}

/// Both synopses, the second on its own line.
fn synopsis(ours: &str, theirs: &str) -> String {
    match (ours.trim(), theirs.trim()) {
        (_, "") => ours.to_owned(),
        ("", _) => theirs.to_owned(),
        (first, second) if first == second => ours.to_owned(),
        (first, second) => format!("{first}\n{second}"),
    }
}

fn add<T: Clone + PartialEq>(ours: &mut Vec<T>, theirs: &[T]) {
    for value in theirs {
        if !ours.contains(value) {
            ours.push(value.clone());
        }
    }
}

const fn is_blank(value: &FieldValue) -> bool {
    match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => text.is_empty(),
        FieldValue::Links(ids) => ids.is_empty(),
        FieldValue::Number(_) | FieldValue::Link(_) => false,
    }
}

/// `title` with the first free number from 2 on, such as "Arrival (2)" (a year in it is no such number); empty stays empty.
pub(super) fn next_title(state: &State, title: &str) -> String {
    let title = title.trim();
    if title.is_empty() {
        return String::new();
    }
    let numbered = title.strip_suffix(')').and_then(|rest| {
        let (stem, number) = rest.rsplit_once(" (")?;
        let number = number.parse::<u32>().ok()?;
        (2..100).contains(&number).then_some((stem, number))
    });
    let (stem, last) = numbered.unwrap_or((title, 1));
    let taken = |name: &str| {
        let name = fold(name);
        let mut live = state.pages.values().filter(|it| it.meta.trashed.is_none());
        live.any(|page| names(page).contains(&name))
    };
    let mut number = last.saturating_add(1);
    loop {
        let name = format!("{stem} ({number})");
        if number == u32::MAX || !taken(&name) {
            return name;
        }
        number = number.saturating_add(1);
    }
}
