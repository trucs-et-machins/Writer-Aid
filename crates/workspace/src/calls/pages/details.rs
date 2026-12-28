//! Merging the details a writer changed into the details a page has now.

use std::collections::BTreeSet;

use wa_api::EditableMeta;
use wa_domain::{FieldChange, FieldKey, FieldValue, Page};

/// Takes from `mine` only what differs from `base`; everything else comes from `current`.
/// True if a value changed on both sides, to different values: `mine` wins there.
pub(super) fn merge(
    base: &EditableMeta,
    mine: EditableMeta,
    current: &EditableMeta,
) -> (EditableMeta, bool) {
    let mut clash = false;
    let forms = [base, &mine];
    let keys: BTreeSet<&FieldKey> = forms
        .into_iter()
        .flat_map(|form| form.fields.keys().chain(form.field_changes.keys()))
        .collect();
    let facts: Vec<(FieldKey, Fact)> = keys
        .into_iter()
        .map(|key| {
            let wanted = fact(&mine, key);
            let kept = pick(&fact(base, key), wanted, &fact(current, key), &mut clash);
            (key.clone(), kept)
        })
        .collect();
    let mut merged = EditableMeta {
        title: pick(&base.title, mine.title, &current.title, &mut clash),
        status: pick(&base.status, mine.status, &current.status, &mut clash),
        synopsis: pick(&base.synopsis, mine.synopsis, &current.synopsis, &mut clash),
        tags: pick(&base.tags, mine.tags, &current.tags, &mut clash),
        aliases: pick(&base.aliases, mine.aliases, &current.aliases, &mut clash),
        fields: current.fields.clone(),
        field_changes: current.field_changes.clone(),
        story_date: pick(
            &base.story_date,
            mine.story_date,
            &current.story_date,
            &mut clash,
        ),
    };
    for (key, fact) in facts {
        put_fact(&mut merged, &key, fact);
    }
    (merged, clash)
}

/// A field's value before any change, and its changes. They are one value: merged apart, a
/// value moved from one to the other could be lost (ADR 0038).
type Fact = (Option<FieldValue>, Vec<FieldChange>);

fn fact(meta: &EditableMeta, key: &FieldKey) -> Fact {
    let changes = meta.field_changes.get(key).cloned();
    (meta.fields.get(key).cloned(), changes.unwrap_or_default())
}

fn put_fact(meta: &mut EditableMeta, key: &FieldKey, (value, changes): Fact) {
    match value {
        Some(value) => meta.fields.insert(key.clone(), value),
        None => meta.fields.remove(key),
    };
    if changes.is_empty() {
        meta.field_changes.remove(key);
    } else {
        meta.field_changes.insert(key.clone(), changes);
    }
}

/// Puts `details` into `page`.
pub(super) fn put(page: &mut Page, details: EditableMeta) {
    page.meta.title = details.title;
    page.meta.status = details.status;
    page.meta.synopsis = details.synopsis;
    page.meta.tags = details.tags;
    page.meta.aliases = details.aliases;
    page.meta.fields = details.fields;
    page.meta.field_changes = details.field_changes;
    page.meta
        .field_changes
        .retain(|_, changes| !changes.is_empty());
    page.meta.story_date = details.story_date;
}

fn pick<T: Clone + PartialEq>(base: &T, mine: T, current: &T, clash: &mut bool) -> T {
    if mine == *base || mine == *current {
        return current.clone();
    }
    *clash |= current != base;
    mine
}
