//! Lenient readers for a gone marker and for the name of a picture whose other fields do not
//! read.

use serde_json::{Map, Value};

use super::{AttachmentTombstone, epoch};
use crate::ids::Id;

/// A gone marker from its fields. A field that does not read takes its default, so the state
/// alone decides that the picture is removed.
pub(super) fn gone_of(mut map: Map<String, Value>) -> AttachmentTombstone {
    let id = map
        .remove("id")
        .and_then(|value| Id::<()>::parse(value.as_str()?).ok());
    let deleted = map
        .remove("deleted")
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_else(epoch);
    AttachmentTombstone {
        id,
        deleted,
        extra: map.into_iter().collect(),
    }
}

/// The name of a picture record, read from the raw object whatever its other fields are; `None`
/// when the bytes are not an object with a text `name`.
pub fn read_name(plain: &[u8]) -> Option<String> {
    let Value::Object(map) = serde_json::from_slice(plain).ok()? else {
        return None;
    };
    map.get("name").and_then(Value::as_str).map(str::to_owned)
}
