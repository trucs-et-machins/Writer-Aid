//! Sheet fields and their values as words.

use wa_domain::{
    FieldChange, FieldKey, FieldValue, KindKey, Page, PageId, PageMeta, StoryCalendar, in_order,
};

use crate::state::State;

/// What stands for a page that is not here.
const MISSING: &str = "(missing page)";
/// What stands for no value in a history.
const UNKNOWN: &str = "nothing known";

/// A field that holds a value or changes.
pub(crate) struct Field<'a> {
    /// Its key.
    pub(crate) key: &'a FieldKey,
    /// Its name on the sheet, or its key.
    pub(crate) label: String,
    /// The value before any change.
    pub(crate) start: Option<&'a FieldValue>,
    /// Its changes, as stored; empty when it never changes.
    pub(crate) changes: &'a [FieldChange],
}

/// The fields of `meta` with a value or changes: in its sheet's order, then any other by key.
pub(crate) fn fields<'a>(state: &'a State, meta: &'a PageMeta) -> Vec<Field<'a>> {
    let sheet = state.spec(&meta.kind).map_or(&[][..], |spec| &spec.fields);
    let mut other: Vec<&FieldKey> = meta
        .fields
        .keys()
        .chain(meta.field_changes.keys())
        .filter(|key| !sheet.iter().any(|field| field.key == **key))
        .collect();
    other.sort_unstable();
    other.dedup();
    let known = sheet.iter().map(|field| (&field.key, field.label.clone()));
    let other = other.into_iter().map(|key| (key, key.to_string()));
    known
        .chain(other)
        .map(|(key, label)| Field {
            key,
            label,
            start: meta.fields.get(key),
            changes: meta.field_changes.get(key).map_or(&[][..], Vec::as_slice),
        })
        .filter(|field| field.start.is_some() || !field.changes.is_empty())
        .collect()
}

/// The name of field `key` on sheets of `kind`, or the key when they do not have it.
pub(crate) fn label(state: &State, kind: &KindKey, key: &FieldKey) -> String {
    state
        .spec(kind)
        .and_then(|spec| spec.fields.iter().find(|field| field.key == *key))
        .map_or_else(|| key.to_string(), |field| field.label.clone())
}

/// Whether `value` is a link to `target`, or has one.
pub(crate) fn links_to(value: &FieldValue, target: PageId) -> bool {
    match value {
        FieldValue::Link(id) => *id == target,
        FieldValue::Links(ids) => ids.contains(&target),
        FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => false,
    }
}

/// A value as words, links by title.
pub(crate) fn plain(state: &State, value: &FieldValue) -> String {
    words(state, value, |page| page.meta.title.clone())
}

/// A value as words, saying which linked pages are in the trash; `None` when it is blank.
pub(super) fn told(state: &State, value: Option<&FieldValue>) -> Option<String> {
    let shown = words(state, value?, |page| {
        let title = match page.meta.title.trim() {
            "" => "Untitled",
            title => title,
        };
        if page.meta.trashed.is_some() {
            format!("{title} (in the trash)")
        } else {
            title.to_owned()
        }
    });
    let shown = shown.trim();
    (!shown.is_empty()).then(|| shown.to_owned())
}

/// The whole history of a field: "blue → grey (from 14 Thaw 312 · evening)".
pub(crate) fn path(
    state: &State,
    start: Option<&FieldValue>,
    changes: &[FieldChange],
    calendar: &StoryCalendar,
) -> String {
    let shown = |value| told(state, value).unwrap_or_else(|| UNKNOWN.to_owned());
    let steps = in_order(changes).into_iter().map(|change| {
        let value = shown(change.value.as_ref());
        format!("{value} (from {})", change.from.name(calendar))
    });
    let all: Vec<String> = core::iter::once(shown(start)).chain(steps).collect();
    all.join(" → ")
}

fn words(state: &State, value: &FieldValue, title: impl Fn(&Page) -> String) -> String {
    let title = |id: &PageId| {
        let page = state.pages.get(id);
        page.map_or_else(|| MISSING.to_owned(), &title)
    };
    match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => text.clone(),
        FieldValue::Number(number) => number.to_string(),
        FieldValue::Link(id) => title(id),
        FieldValue::Links(ids) => ids.iter().map(title).collect::<Vec<_>>().join(", "),
    }
}
