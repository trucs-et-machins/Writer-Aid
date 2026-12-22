//! Decoding one stored record: its lineage, and whether this version would write it back whole.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use wa_sync::lineage::{KEY, Lineage};

/// A decrypted record and its lineage; `None` unless this version understands it and would
/// write back everything it says (ADR 0014).
pub(crate) fn parse<T: DeserializeOwned + Serialize>(plain: &[u8]) -> Option<(T, Lineage)> {
    let mut json: Value = serde_json::from_slice(plain).ok()?;
    let lineage = Lineage::of(&json);
    json.as_object_mut()?.remove(KEY);
    let record = T::deserialize(&json).ok()?;
    let back = serde_json::to_value(&record).ok()?;
    holds_all(&back, &json).then_some((record, lineage))
}

/// Whether `whole` has every value of `part`, at every level; it may have more keys.
fn holds_all(whole: &Value, part: &Value) -> bool {
    match (whole, part) {
        (Value::Object(whole), Value::Object(part)) => part
            .iter()
            .all(|(key, value)| whole.get(key).is_some_and(|held| holds_all(held, value))),
        (Value::Array(whole), Value::Array(part)) => {
            whole.len() == part.len()
                && whole
                    .iter()
                    .zip(part)
                    .all(|(held, value)| holds_all(held, value))
        },
        (whole, part) => whole == part,
    }
}
