//! Pins and maps in the plain backup: written whole, read back in the same place.

use std::collections::BTreeMap;

use serde_json::json;

use super::{
    BackupOptions, BackupPin, ExportScope, PINS_FILE, backup_counts, backup_has_pins,
    export_backup_with, rebind_pins, select_pins,
};
use crate::ids::{ImageId, PageId, PinId};
use crate::import::read_backup;
use crate::page::Page;
use crate::pin::{MapSpec, Pin};
use crate::time::Timestamp;

const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);
/// Most pins of one map an import brings in.
const PER_MAP: u16 = 1_000;
/// Largest pin an import accepts, as JSON.
const PIN_BYTES: usize = 63 * 1024;

const fn id(number: u8) -> PageId {
    PageId::from_bytes([number; 16])
}

fn page(number: u8, kind: &str, map: Option<MapSpec>) -> (PageId, Page) {
    let json = json!({"id": id(number), "body": "", "meta": {"kind": kind,
        "title": format!("Page {number}"), "parent": null, "rank": "a1", "created": 0,
        "updated": 0}});
    let mut page: Page = serde_json::from_value(json).unwrap();
    page.meta.map = map;
    (page.id, page)
}

fn picture(image: Option<u8>) -> MapSpec {
    let image = image.map(|number| ImageId::from_bytes([number; 16]));
    let extra = BTreeMap::new();
    MapSpec { image, extra }
}

/// Two maps with a picture (one of another kind), two without, and two places.
fn atlas() -> BTreeMap<PageId, Page> {
    BTreeMap::from([
        page(1, "map", Some(picture(Some(1)))),
        page(2, "place", Some(picture(Some(2)))),
        page(3, "map", None),
        page(4, "map", Some(picture(None))),
        page(5, "place", None),
        page(6, "place", None),
    ])
}

fn pin(number: u16, map: u8, page: u8) -> Pin {
    let mut bytes = [0; 16];
    bytes[..2].copy_from_slice(&number.to_be_bytes());
    Pin {
        id: PinId::from_bytes(bytes),
        map: id(map),
        page: id(page),
        x: number,
        y: 10_000 - number,
        label: format!("the well \"{number}\" – é"),
        conflict: number == 2,
        of: None,
        created: Timestamp::from_millis(NOW.millis() + i64::from(number)),
        updated: Timestamp::from_millis(NOW.millis() + 5_001),
        extra: BTreeMap::from([("hue".to_owned(), json!({"red": number}))]),
    }
}

fn export(pins: &[&Pin], scope: &ExportScope) -> Vec<(String, String)> {
    let options = BackupOptions {
        scope,
        app_version: "0.0.0",
        now: NOW,
    };
    export_backup_with(&atlas(), &BTreeMap::new(), &[], pins, options)
        .into_iter()
        .map(|file| (file.path, file.content))
        .collect()
}

fn same<T: Copy + Ord>(ids: impl Iterator<Item = T>) -> BTreeMap<T, T> {
    ids.map(|id| (id, id)).collect()
}

#[test]
fn pins_come_back_equal_and_in_the_same_place() {
    let pins = [pin(1, 1, 5), pin(2, 1, 6), pin(3, 2, 5), pin(10_000, 2, 5)];
    let read = read_backup(&export(&pins.each_ref(), &ExportScope::Vault), NOW);
    assert!(read.skipped.is_empty(), "{:?}", read.skipped);
    let (chosen, left) = select_pins(read.pins, &same(atlas().into_keys()));
    assert_eq!(left, 0, "none left out");
    let ids = same(pins.iter().map(|pin| pin.id));
    let later = Timestamp::from_millis(0);
    let back = rebind_pins(chosen, &same(atlas().into_keys()), &ids, later);
    assert_eq!(back, pins, "every pin as it was");
}

#[test]
fn a_backup_holds_the_pins_and_maps_of_its_pages_only_and_says_how_many() {
    let pins = [pin(1, 1, 5), pin(2, 1, 6), pin(3, 2, 5), pin(4, 4, 6)];
    let some = |ids: &[u8]| ExportScope::Pages {
        ids: ids.iter().copied().map(id).collect(),
    };
    for (scope, kept, maps, pictures) in [
        (ExportScope::Vault, vec![1, 2, 3, 4], 4, 2),
        (some(&[1, 5]), vec![1], 1, 1),
        (some(&[2, 5, 6]), vec![3], 1, 1),
        (some(&[3, 4]), vec![], 2, 0),
        (some(&[5, 6]), vec![], 0, 0),
    ] {
        let read = read_backup(&export(&pins.each_ref(), &scope), NOW);
        let numbers: Vec<u16> = read.pins.iter().map(|pin| pin.x).collect();
        assert_eq!(numbers, kept, "the pins written for {scope:?}");
        let counts = backup_counts(&atlas(), &pins.each_ref(), &scope);
        let told = (counts.maps, counts.images_left_out, counts.pins);
        let written = u32::try_from(kept.len()).unwrap();
        assert_eq!(told, (maps, pictures, written), "announced for {scope:?}");
        let manifest = read.manifest.unwrap();
        let listed = [manifest.maps, manifest.images_left_out, manifest.pins];
        let listed = listed.map(Option::unwrap_or_default);
        assert_eq!(listed, [maps, pictures, written], "listed for {scope:?}");
    }
}

#[test]
fn only_a_pins_file_with_a_readable_pin_counts_as_having_pins() {
    let one = pin(1, 1, 5);
    let files = export(&[&one], &ExportScope::Vault);
    assert!(backup_has_pins(&files), "a backup with a pin");
    let text = files
        .iter()
        .find_map(|(path, text)| (path == PINS_FILE).then_some(text.as_str()))
        .unwrap();
    for (path, content) in [
        ("Notes/writer-aid-pins.json", text),
        (PINS_FILE, r#"{"pins":[]}"#),
        (PINS_FILE, r#"{"pins":[{"id":"?"}]}"#),
        (PINS_FILE, "torn"),
    ] {
        let other = [(path.to_owned(), content.to_owned())];
        assert!(!backup_has_pins(&other), "{path}: {content}");
    }
}

#[test]
fn an_import_takes_the_first_thousand_pins_of_each_map_whose_pages_came_along() {
    let backup = |pins: &[Pin]| pins.iter().map(BackupPin::of).collect::<Vec<_>>();
    let first: Vec<Pin> = (0..PER_MAP).map(|n| pin(n, 1, 5)).collect();
    let second: Vec<Pin> = (2_000..2_003).map(|n| pin(n, 2, 5)).collect();
    let ids = same([id(1), id(2), id(5)].into_iter());
    let full = backup(&[first.clone(), second.clone()].concat());
    assert_eq!(
        select_pins(full.clone(), &ids),
        (full.clone(), 0),
        "all fit"
    );
    let strangers = [pin(3_000, 1, 6), pin(3_001, 4, 5)];
    let over = [pin(1_000, 1, 5), pin(1_001, 1, 5)];
    let many = backup(&[&strangers[..], &first, &over, &second].concat());
    assert_eq!(select_pins(many, &ids), (full, 4), "the rest is counted");
}

#[test]
fn a_pin_of_63_kib_is_read_and_one_byte_more_is_not() {
    let sized = |bytes: usize| {
        let mut pin = BackupPin::of(&pin(1, 1, 5));
        pin.extra.insert("later".into(), json!(""));
        let empty = serde_json::to_string(&pin).unwrap().len();
        let filler = "x".repeat(bytes - empty);
        pin.extra.insert("later".into(), json!(filler));
        let text = json!({ "pins": [pin] }).to_string();
        let read = read_backup(&[(PINS_FILE.to_owned(), text)], NOW);
        (read.pins.len(), read.skipped.len())
    };
    assert_eq!(sized(PIN_BYTES), (1, 0), "at the limit");
    assert_eq!(
        sized(PIN_BYTES + 1),
        (0, 1),
        "one past, and named as left out"
    );
}
