//! Facts that change in the story (ADR 0038), as the sheet shows and saves them: their words,
//! the path "blue → grey", and whether a scene still is where a change took its date. Pure.

pub mod act;

use core::ops::RangeInclusive;

use wa_api::{EditableMeta, TimelineEntry, TitleEntry};
use wa_domain::{FieldChange, FieldKey, FieldValue, StoryCalendar, StoryDate};

use self::act::Fact;
use crate::screens::page::text::shown_title;

/// Stands for a value that is not known.
pub const NOTHING: &str = "nothing known";
/// Stands for a linked page the title list does not hold.
pub const MISSING: &str = "(missing or in the trash)";

/// A value as words; `None` when it is blank. A link to a page that is not here still reads.
pub fn words(value: &FieldValue, titles: &[TitleEntry]) -> Option<String> {
    let name = |id| {
        let entry = titles.iter().find(|entry| entry.id == id);
        entry.map_or_else(|| MISSING.to_owned(), |entry| shown_title(&entry.title))
    };
    let text = match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => text.trim().to_owned(),
        FieldValue::Number(number) => number.to_string(),
        FieldValue::Link(id) => name(*id),
        FieldValue::Links(ids) => ids
            .iter()
            .map(|id| name(*id))
            .collect::<Vec<_>>()
            .join(", "),
    };
    (!text.is_empty()).then_some(text)
}

/// A value as words, or [`NOTHING`].
pub fn known(value: Option<&FieldValue>, titles: &[TitleEntry]) -> String {
    value
        .and_then(|value| words(value, titles))
        .unwrap_or_else(|| NOTHING.to_owned())
}

/// Every value in story order, "blue → grey"; `None` without a value and without changes.
pub fn path(
    start: Option<&FieldValue>,
    changes: &[FieldChange],
    titles: &[TitleEntry],
) -> Option<String> {
    if changes.is_empty() {
        return words(start?, titles);
    }
    let later = wa_domain::in_order(changes)
        .into_iter()
        .map(|change| change.value.as_ref());
    let steps: Vec<String> = core::iter::once(start)
        .chain(later)
        .map(|value| known(value, titles))
        .collect();
    Some(steps.join(" → "))
}

/// One change in a sentence: "grey, from 14 Thaw 312 · evening".
pub fn line(change: &FieldChange, calendar: &StoryCalendar, titles: &[TitleEntry]) -> String {
    let value = known(change.value.as_ref(), titles);
    let value = match value.strip_suffix('.') {
        Some(sentence) if !sentence.ends_with('.') => sentence,
        _ => value.as_str(),
    };
    format!("{value}, from {}", change.from.name(calendar))
}

/// Whether the field `key` has changes.
pub fn changes_in_story(meta: &EditableMeta, key: &FieldKey) -> bool {
    meta.field_changes
        .get(key)
        .is_some_and(|changes| !changes.is_empty())
}

/// Whether the field `key` holds a value at some time in the story.
pub fn answered(meta: &EditableMeta, key: &FieldKey) -> bool {
    meta.fields.contains_key(key) || changes_in_story(meta, key)
}

/// The first field holding an option at some time, every one of its values in story order.
pub fn first_choice(meta: &EditableMeta, titles: &[TitleEntry]) -> Option<String> {
    let keys = meta.fields.keys().chain(meta.field_changes.keys());
    let keys: std::collections::BTreeSet<&FieldKey> = keys.collect();
    keys.into_iter().find_map(|key| {
        let fact = Fact::of(meta, key);
        let chosen = fact
            .values()
            .any(|value| matches!(value, FieldValue::Choice(_)));
        chosen
            .then(|| path(fact.start.as_ref(), &fact.changes, titles))
            .flatten()
    })
}

/// Where the scene of a change is now, when that is no longer the day of the change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The scene's title.
    pub title: String,
    /// How its date reads now.
    pub when: String,
    /// Its date now.
    pub date: StoryDate,
}

/// The current date of the scene `change` took its date from, if the scene is dated and no
/// longer covers the day of the change.
pub fn moved(change: &FieldChange, timeline: &[TimelineEntry]) -> Option<Moved> {
    let scene = change.scene?;
    let entry = timeline.iter().find(|entry| entry.page.id == scene)?;
    (!days(&entry.date).contains(&change.from.day)).then(|| Moved {
        title: shown_title(&entry.page.title),
        when: entry.when.clone(),
        date: entry.date.clone(),
    })
}

/// Whether change `at` of `fact` can move to one of the days of `date` and stay strictly
/// between the changes around it.
pub fn fits(fact: &Fact, at: usize, date: &StoryDate) -> bool {
    let day = |n: Option<usize>| Some(fact.changes.get(n?)?.from.day);
    let (first, last) = days(date).into_inner();
    let first = day(at.checked_sub(1)).map_or(first, |before| first.max(before.saturating_add(1)));
    let last = day(at.checked_add(1)).map_or(last, |after| last.min(after.saturating_sub(1)));
    first <= last
}

/// The days a date covers.
pub fn days(date: &StoryDate) -> RangeInclusive<i64> {
    date.start.day..=date.last_day()
}

#[cfg(test)]
mod tests;
