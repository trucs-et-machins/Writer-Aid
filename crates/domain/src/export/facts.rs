//! Facts by story date in the backup (ADR 0038): whether it holds any, which makes it format 3,
//! and the readable `field-changes` list of a page file, which an import ignores.

use std::collections::{BTreeMap, BTreeSet};

use super::front::{Links, position};
use crate::calendar::StoryCalendar;
use crate::fact::FieldChange;
use crate::ids::{PageId, SnapshotId};
use crate::kind::TemplateSpec;
use crate::page::{FieldValue, Page, PageMeta};
use crate::slug::FieldKey;
use crate::snapshot::Snapshot;

/// Front matter key of the readable list. A sheet field never gets it: one whose key starts
/// like this is written with another prefix before it.
pub(super) const LIST_KEY: &str = "field-changes";
/// How a page that is not here reads.
const MISSING: &str = "(missing page)";
/// How a change without a value reads.
const NOTHING: &str = "nothing known";

/// Whether an exported page, or a snapshot of one, holds facts by story date.
pub(super) fn any(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    exported: &BTreeSet<PageId>,
) -> bool {
    let of_pages = exported.iter().filter_map(|id| pages.get(id));
    let of_snapshots = snapshots
        .values()
        .filter(|snapshot| exported.contains(&snapshot.page));
    of_pages
        .map(|page| &page.meta)
        .chain(of_snapshots.map(|snapshot| &snapshot.meta))
        .any(|meta| !meta.field_changes.is_empty())
}

/// One line per change, in story order, then in template order.
pub(super) fn lines(
    meta: &PageMeta,
    spec: Option<&TemplateSpec>,
    links: &Links<'_>,
    calendar: &StoryCalendar,
) -> Vec<String> {
    let mut changes: Vec<(&FieldKey, &FieldChange)> = meta
        .field_changes
        .iter()
        .flat_map(|(key, list)| list.iter().map(move |change| (key, change)))
        .collect();
    changes.sort_by_key(|(key, change)| (change.from.day, position(spec, key)));
    let line = |(key, change): (&FieldKey, &FieldChange)| {
        let when = change.from.name(calendar);
        let value = words(change.value.as_ref(), links);
        format!("{}, from {when}: {value}", label(spec, key))
    };
    changes.into_iter().map(line).collect()
}

/// The field's name on the sheet, or its key when the template does not name it.
fn label<'a>(spec: Option<&'a TemplateSpec>, key: &'a FieldKey) -> &'a str {
    spec.and_then(|spec| spec.fields.iter().find(|field| &field.key == key))
        .map(|field| field.label.trim())
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| key.as_str())
}

/// The value as people read it, links by title.
fn words(value: Option<&FieldValue>, links: &Links<'_>) -> String {
    let link = |id: &PageId| links.value(*id).unwrap_or_else(|| MISSING.to_owned());
    let text = match value {
        None => String::new(),
        Some(FieldValue::Text(text) | FieldValue::Choice(text)) => text.trim().to_owned(),
        Some(FieldValue::Number(number)) => number.to_string(),
        Some(FieldValue::Link(id)) => link(id),
        Some(FieldValue::Links(ids)) => ids.iter().map(link).collect::<Vec<_>>().join(", "),
    };
    if text.is_empty() {
        NOTHING.to_owned()
    } else {
        text
    }
}
