//! Facts that change at a story date: "blue eyes until the accident" (ADR 0038). A sheet
//! field keeps the value before any change, and a list says what it becomes and when.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ids::PageId;
use crate::page::{Extra, FieldValue};
use crate::slug::FieldKey;
use crate::story_date::StoryMoment;

/// The changes of a sheet's fields, by field. A field that never changes is not in it.
pub type FieldChanges = BTreeMap<FieldKey, Vec<FieldChange>>;

/// From one story day on, a sheet field holds another value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    /// When it changes. Only the day counts; the time is shown, never compared.
    pub from: StoryMoment,
    /// What holds from then on; `None` when nothing is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<FieldValue>,
    /// The scene the date was taken from. It never moves the date by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<PageId>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// One field as seen from some story days.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactAt<'a> {
    /// What held when those days began.
    pub before: Option<&'a FieldValue>,
    /// The changes on those days, in order. The scene may be before or after each.
    pub during: Vec<&'a FieldChange>,
}

/// Changes in story order: by day, those of one day as listed.
pub fn in_order(changes: &[FieldChange]) -> Vec<&FieldChange> {
    let mut sorted: Vec<&FieldChange> = changes.iter().collect();
    sorted.sort_by_key(|change| change.from.day);
    sorted
}

/// What a field holds on the days `first..=last`, from its value before any change.
pub fn fact_at<'a>(
    start: Option<&'a FieldValue>,
    changes: &'a [FieldChange],
    (first, last): (i64, i64),
) -> FactAt<'a> {
    let mut before = start;
    let mut during = Vec::new();
    for change in in_order(changes) {
        if change.from.day < first {
            before = change.value.as_ref();
        } else if change.from.day <= last {
            during.push(change);
        }
    }
    FactAt { before, during }
}

/// Adds `change` in story order: on its day after those listed, except before one whose
/// clock time is known to be later.
pub fn add_change(changes: &mut Vec<FieldChange>, change: FieldChange) {
    changes.sort_by_key(|held| held.from.day);
    let (day, time) = change.from.order();
    let at = changes.iter().position(|held| {
        let (held_day, held_time) = held.from.order();
        held_day > day || (held_day == day && time.is_some() && held_time > time)
    });
    changes.insert(at.unwrap_or(changes.len()), change);
}

#[cfg(test)]
mod tests;
