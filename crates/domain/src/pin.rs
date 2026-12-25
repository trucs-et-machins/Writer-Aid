//! Pins: one place on a map picture, stored as a record of its own (ADR 0029). A map is a
//! page of kind `map`; its picture is named by [`MapSpec`] in the page's metadata.

use serde::{Deserialize, Serialize};

use crate::ids::{ImageId, PageId, PinId};
use crate::page::Extra;
use crate::time::Timestamp;

/// Largest position of a pin, on both axes: a fraction of the picture times 10 000.
pub const POSITION_MAX: u16 = 10_000;
/// Longest label of a pin, in characters.
pub const LABEL_MAX: usize = 80;
/// Most pins a map holds when a new pin is saved; a merge may leave more.
pub const PINS_PER_MAP_MAX: usize = 200;

/// The picture of a map page. Its absence means the map has no picture yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSpec {
    /// The picture, as stored under `attachments/` and `blobs/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageId>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A pin on a map: a page placed at a point of the picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    /// Random id; also the file name.
    pub id: PinId,
    /// The map the pin sits on.
    pub map: PageId,
    /// The page the pin points at.
    pub page: PageId,
    /// Horizontal position, in 1/10 000 of the picture's width.
    pub x: u16,
    /// Vertical position, in 1/10 000 of the picture's height.
    pub y: u16,
    /// Short text shown next to the pin; empty when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Whether sync kept this pin from a version that lost a conflict.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub conflict: bool,
    /// The pin a conflict copy was made from; a save drops it with `conflict`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PinId>,
    /// When it was made.
    pub created: Timestamp,
    /// When it last changed.
    pub updated: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Marker left in a pin's file once it was removed, or its map or page purged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinTombstone {
    /// The pin it replaces; also the file name.
    pub id: PinId,
    /// When it was written.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// What is stored in a pin file: the pin, or the marker of its removal. A `state` this
/// version does not know fails to read, so the file is kept as it is (a newer record).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PinRecord {
    /// A live pin.
    Live(Box<Pin>),
    /// A removed pin; kept so the removal reaches every device.
    Gone(Box<PinTombstone>),
}

impl PinRecord {
    /// The pin's id, whichever state it is in.
    pub const fn id(&self) -> PinId {
        match self {
            Self::Live(pin) => pin.id,
            Self::Gone(gone) => gone.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MapSpec, PinRecord};

    const LIVE: &str = r#"{"state":"live","id":"00000000000000000000000003",
        "map":"00000000000000000000000001","page":"00000000000000000000000002",
        "x":2500,"y":7500,"label":"the well","created":1,"updated":2,"hue":"red"}"#;

    #[test]
    fn live_pin_keeps_unknown_keys_and_optional_defaults() {
        let record: PinRecord = serde_json::from_str(LIVE).unwrap();
        let PinRecord::Live(pin) = &record else {
            panic!("a live pin");
        };
        assert_eq!((pin.x, pin.y, pin.label.as_str()), (2500, 7500, "the well"));
        assert!(!pin.conflict, "conflict defaults to false");
        let written = serde_json::to_value(&record).unwrap();
        assert_eq!(written["hue"], "red", "unknown key written back");
        assert!(
            written.get("conflict").is_none(),
            "false conflict is omitted"
        );
        let again: PinRecord = serde_json::from_value(written).unwrap();
        assert_eq!(again, record, "a second read is the same");
    }

    #[test]
    fn out_of_range_position_and_long_label_are_read_not_refused() {
        let text = LIVE.replace("\"x\":2500", "\"x\":10001").replace(
            "\"the well\"",
            "\"a label that is far longer than eighty characters, kept as it is for the reader\"",
        );
        let record: PinRecord = serde_json::from_str(&text).unwrap();
        let again = serde_json::to_string(&record).unwrap();
        assert!(again.contains("10001"), "position kept as it arrived");
        assert!(again.contains("kept as it is"), "label kept whole");
    }

    #[test]
    fn a_ten_thousand_character_label_reads() {
        let label = "x".repeat(10_000);
        let text = LIVE.replace("\"the well\"", &format!("\"{label}\""));
        let record: PinRecord = serde_json::from_str(&text).unwrap();
        let PinRecord::Live(pin) = record else {
            panic!("a live pin");
        };
        assert_eq!(pin.label.len(), 10_000, "kept whole");
    }

    #[test]
    fn a_position_beyond_u16_is_a_newer_record() {
        let text = LIVE.replace("\"x\":2500", "\"x\":70000");
        let read: Result<PinRecord, _> = serde_json::from_str(&text);
        read.expect_err("does not fit a u16: read as newer");
    }

    #[test]
    fn marker_keeps_unknown_keys() {
        let text = r#"{"state":"gone","id":"00000000000000000000000003","deleted":5,"note":"x"}"#;
        let record: PinRecord = serde_json::from_str(text).unwrap();
        assert!(matches!(record, PinRecord::Gone(_)), "gone");
        assert_eq!(serde_json::to_string(&record).unwrap(), text, "unchanged");
    }

    #[test]
    fn unknown_state_is_a_newer_record() {
        let text = LIVE.replace("\"live\"", "\"later\"");
        let read: Result<PinRecord, _> = serde_json::from_str(&text);
        read.expect_err("a newer state is not read");
    }

    #[test]
    fn a_copy_names_its_source_and_a_record_without_one_reads() {
        let bare: PinRecord = serde_json::from_str(LIVE).unwrap();
        let written = serde_json::to_value(&bare).unwrap();
        assert!(written.get("of").is_none(), "none is omitted");
        let text = LIVE.replace("\"hue\"", "\"of\":\"00000000000000000000000009\",\"hue\"");
        let copy: PinRecord = serde_json::from_str(&text).unwrap();
        let PinRecord::Live(pin) = &copy else {
            panic!("a live pin");
        };
        assert!(
            pin.of.is_some() && !pin.extra.contains_key("of"),
            "read as `of`"
        );
        let again = serde_json::to_string(&copy).unwrap();
        assert_eq!(serde_json::from_str::<PinRecord>(&again).unwrap(), copy);
    }

    #[test]
    fn map_spec_keeps_unknown_keys() {
        let text = r#"{"image":"1pj6se48sc43j6kvzvt5g08jrt","grid":4}"#;
        let spec: MapSpec = serde_json::from_str(text).unwrap();
        assert!(spec.image.is_some(), "image read");
        let written = serde_json::to_value(&spec).unwrap();
        assert_eq!(written["grid"], 4, "unknown key written back");
        let bare: MapSpec = serde_json::from_str("{}").unwrap();
        assert_eq!(serde_json::to_string(&bare).unwrap(), "{}", "no picture");
    }
}
