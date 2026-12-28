//! Pins in the backup: one JSON file at the root, beside the marks file (ADR 0015, ADR 0029).
//!
//! A backup with pins is at least format 2 (see [`super::manifest`]), so readers before 0.7
//! refuse it whole; the format never says whether there are pins, only this file does.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::ExportFile;
use crate::ids::{PageId, PinId};
use crate::page::Extra;
use crate::pin::{LABEL_MAX, POSITION_MAX, Pin};
use crate::time::Timestamp;

/// File name of the pins file, at the root of the export folder.
pub const PINS_FILE: &str = "writer-aid-pins.json";

/// Most pins an import adds to one map: a merge may leave a map above the limit for saving.
const IMPORT_PINS_PER_MAP_MAX: usize = 1_000;
/// Largest pin read, as JSON: a stored record holds 64 KiB, its own few keys included.
const PIN_BYTES_MAX: usize = 63 * 1024;
/// Keys the stored record writes itself, which a pin's unknown keys must not repeat.
const RECORD_KEYS: [&str; 2] = ["state", "of"];

/// One pin as the backup holds it: times as ISO 8601 UTC text, ids as they were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupPin {
    /// The pin's id in the exported vault.
    pub id: PinId,
    /// The exported map it sits on.
    pub map: PageId,
    /// The exported page it points at.
    pub page: PageId,
    /// Horizontal position, in 1/10 000 of the picture's width.
    pub x: u16,
    /// Vertical position, in 1/10 000 of the picture's height.
    pub y: u16,
    /// The label; empty when none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// When it was made.
    #[serde(default)]
    pub created: String,
    /// When it last changed.
    #[serde(default)]
    pub updated: String,
    /// A version sync kept as another pin.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub conflict: bool,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

impl BackupPin {
    /// The pin as exported.
    pub fn of(pin: &Pin) -> Self {
        let iso = |time: Timestamp| time.to_iso().unwrap_or_default();
        Self {
            id: pin.id,
            map: pin.map,
            page: pin.page,
            x: pin.x,
            y: pin.y,
            label: pin.label.clone(),
            created: iso(pin.created),
            updated: iso(pin.updated),
            conflict: pin.conflict,
            extra: pin.extra.clone(),
        }
    }

    /// Whether the position, label and size fit what a stored pin may hold.
    fn fits(&self) -> bool {
        self.x <= POSITION_MAX
            && self.y <= POSITION_MAX
            && self.label.chars().count() <= LABEL_MAX
            && serde_json::to_vec(self).is_ok_and(|json| json.len() <= PIN_BYTES_MAX)
    }

    /// The pin without the unknown keys that the stored record writes itself.
    fn without_record_keys(mut self) -> Self {
        self.extra
            .retain(|key, _| !RECORD_KEYS.contains(&key.as_str()));
        self
    }
}

/// The pins file: `{"pins": [...]}`, kept as raw values so one bad pin spoils no other.
#[derive(Debug, Default, Serialize, Deserialize)]
struct PinsFile<T> {
    pins: Vec<T>,
}

/// The pins file for the pins whose map and page are both `exported`; `None` when there are
/// none, so backups without pins stay as they were. Answers the file and the pin count.
pub(super) fn render<'a>(
    pins: impl Iterator<Item = &'a Pin>,
    exported: &BTreeSet<PageId>,
) -> Option<(ExportFile, usize)> {
    let mut kept: Vec<&Pin> = pins
        .filter(|pin| exported.contains(&pin.map) && exported.contains(&pin.page))
        .collect();
    if kept.is_empty() {
        return None;
    }
    kept.sort_by_key(|pin| (pin.map, pin.created, pin.id));
    let file = PinsFile {
        pins: kept.iter().map(|pin| BackupPin::of(pin)).collect(),
    };
    let text = serde_json::to_string_pretty(&file).ok()?;
    let content = format!("{text}\n");
    let path = PINS_FILE.to_owned();
    Some((ExportFile { path, content }, kept.len()))
}

/// The pins a pins file holds that fit the limits, and how many entries could not be read
/// (a newer kind, a hand edit, a position or label out of range, too large, a repeated id);
/// `None` if the file itself is not a pins file.
pub(crate) fn read(text: &str) -> Option<(Vec<BackupPin>, usize)> {
    let file: PinsFile<serde_json::Value> = serde_json::from_str(text).ok()?;
    let total = file.pins.len();
    let mut seen = BTreeSet::new();
    let pins: Vec<BackupPin> = file
        .pins
        .into_iter()
        .filter_map(|value| serde_json::from_value::<BackupPin>(value).ok())
        .map(BackupPin::without_record_keys)
        .filter(BackupPin::fits)
        .filter(|pin| seen.insert(pin.id))
        .collect();
    let bad = total - pins.len();
    Some((pins, bad))
}

/// Whether the files of a backup hold at least one pin that can be read.
pub fn backup_has_pins(files: &[(String, String)]) -> bool {
    files
        .iter()
        .filter(|(path, _)| path == PINS_FILE)
        .any(|(_, text)| read(text).is_some_and(|(pins, _)| !pins.is_empty()))
}

/// The pins among `pins` whose map and page `ids` maps, at most 1 000 per map; answers them and
/// how many were left out.
pub fn select_pins(
    pins: Vec<BackupPin>,
    ids: &BTreeMap<PageId, PageId>,
) -> (Vec<BackupPin>, usize) {
    let total = pins.len();
    let mut per_map: BTreeMap<PageId, usize> = BTreeMap::new();
    let kept: Vec<BackupPin> = pins
        .into_iter()
        .filter(|pin| ids.contains_key(&pin.map) && ids.contains_key(&pin.page))
        .filter(|pin| {
            let count = per_map.entry(pin.map).or_default();
            *count += 1;
            *count <= IMPORT_PINS_PER_MAP_MAX
        })
        .collect();
    let left = total - kept.len();
    (kept, left)
}

/// The selected pins with their new ids (`pin_ids`) and the new page and map ids; missing
/// times become `now`.
pub fn rebind_pins(
    pins: Vec<BackupPin>,
    ids: &BTreeMap<PageId, PageId>,
    pin_ids: &BTreeMap<PinId, PinId>,
    now: Timestamp,
) -> Vec<Pin> {
    let rebound = pins.into_iter().filter_map(|pin| {
        let map = *ids.get(&pin.map)?;
        let page = *ids.get(&pin.page)?;
        let id = *pin_ids.get(&pin.id)?;
        let created = Timestamp::parse_iso(&pin.created).unwrap_or(now);
        Some(Pin {
            id,
            map,
            page,
            x: pin.x,
            y: pin.y,
            label: pin.label,
            conflict: pin.conflict,
            of: None,
            created,
            updated: Timestamp::parse_iso(&pin.updated).unwrap_or(created),
            extra: pin.extra,
        })
    });
    rebound.collect()
}

#[cfg(test)]
mod tests {
    use super::read;

    const ONE: &str = r#"{"pins":[{"id":"00000000000000000000000003",
        "map":"00000000000000000000000001","page":"00000000000000000000000002",
        "x":2500,"y":7500,"label":"the well","created":"2026-12-01T10:00:00.000Z",
        "updated":"2026-12-01T10:00:00.000Z","hue":"red"}]}"#;

    #[test]
    fn unknown_pin_keys_are_kept_and_a_bad_pin_is_counted() {
        let (pins, bad) = read(ONE).unwrap();
        assert_eq!((pins.len(), bad), (1, 0));
        let written = serde_json::to_value(&pins[0]).unwrap();
        assert_eq!(written["hue"], "red", "unknown key written back");
        let broken = ONE.replace("\"x\":2500", "\"x\":10001");
        let (out_of_range, counted) = read(&broken).unwrap();
        assert_eq!(
            (out_of_range.len(), counted),
            (0, 1),
            "out of range is counted"
        );
        assert!(read("not json").is_none(), "a damaged file is not read");
    }

    #[test]
    fn record_keys_are_dropped_and_an_oversized_pin_is_counted() {
        let hand_edit = ONE.replace(
            "\"hue\":\"red\"",
            "\"hue\":\"red\",\"state\":\"gone\",\"of\":7",
        );
        let (pins, bad) = read(&hand_edit).unwrap();
        assert_eq!((pins.len(), bad), (1, 0));
        assert!(!pins[0].extra.contains_key("state"), "not repeated");
        assert!(!pins[0].extra.contains_key("of"), "nor a broken source");
        assert!(pins[0].extra.contains_key("hue"), "others stay");
        let huge = ONE.replace("red", &"r".repeat(64 * 1024));
        let (kept, counted) = read(&huge).unwrap();
        assert_eq!((kept.len(), counted), (0, 1), "too large to store");
    }

    #[test]
    fn a_repeated_pin_id_is_counted_with_the_bad_ones() {
        let inner = ONE
            .trim_start_matches(r#"{"pins":["#)
            .trim_end_matches("]}");
        let twice = format!(r#"{{"pins":[{inner},{inner}]}}"#);
        let (pins, bad) = read(&twice).unwrap();
        assert_eq!(
            (pins.len(), bad),
            (1, 1),
            "the second copy is counted, not kept"
        );
    }
}
