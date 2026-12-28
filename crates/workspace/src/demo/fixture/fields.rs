//! Sheet values of the demo fixture, and what they become at a story date.

use std::collections::BTreeMap;

use serde::Deserialize;
use wa_api::ApiError;
use wa_domain::{FieldChange, FieldChanges, FieldKey, FieldValue, PageId, StoryMoment};

use super::super::demo_page_id;
use super::bad;

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub(super) enum Field {
    Text(String),
    Number(i64),
    Choice(String),
    Link(String),
    Links(Vec<String>),
}

/// One change: `scene` is a `#key`.
#[derive(Deserialize)]
pub(super) struct Change {
    from: StoryMoment,
    value: Option<Field>,
    scene: Option<String>,
}

/// The changes of every field, as stored.
pub(super) fn changes(all: BTreeMap<FieldKey, Vec<Change>>) -> Result<FieldChanges, ApiError> {
    all.into_iter()
        .map(|(key, list)| {
            let list = list.into_iter().map(change);
            Ok((key, list.collect::<Result<_, ApiError>>()?))
        })
        .collect()
}

fn change(change: Change) -> Result<FieldChange, ApiError> {
    Ok(FieldChange {
        from: change.from,
        value: change.value.map(value).transpose()?,
        scene: change.scene.as_deref().map(reference).transpose()?,
        extra: wa_domain::Extra::new(),
    })
}

/// The value, with `#key` turned into ids.
pub(super) fn value(field: Field) -> Result<FieldValue, ApiError> {
    Ok(match field {
        Field::Text(text) => FieldValue::Text(text),
        Field::Number(number) => FieldValue::Number(number),
        Field::Choice(choice) => FieldValue::Choice(choice),
        Field::Link(key) => FieldValue::Link(reference(&key)?),
        Field::Links(keys) => FieldValue::Links(
            keys.iter()
                .map(|key| reference(key))
                .collect::<Result<_, _>>()?,
        ),
    })
}

fn reference(value: &str) -> Result<PageId, ApiError> {
    value
        .strip_prefix('#')
        .map(demo_page_id)
        .ok_or_else(|| bad("a link field value must start with #"))
}
