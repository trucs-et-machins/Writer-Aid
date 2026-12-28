use serde_json::{Value, json};

use super::read_backup;
use crate::export::{MARKS_FILE, PINS_FILE};
use crate::time::Timestamp;

const ID: &str = "00000000000000000000000001";

/// How many entries of `list` are read from `file`, and the files the import skipped.
fn read(file: &str, list: &Value) -> (usize, Vec<String>) {
    let files = [(file.to_owned(), list.to_string())];
    let backup = read_backup(&files, Timestamp::from_millis(0));
    let skipped = backup.skipped.into_iter().map(|skip| skip.file).collect();
    (backup.marks.len() + backup.pins.len(), skipped)
}

#[test]
fn a_marks_or_pins_file_is_reported_only_when_an_entry_was_left_out() {
    let mark = json!({"id": ID, "page": ID, "kind": "fix", "anchor": {"quote": "sea"}});
    let pin = json!({"id": ID, "map": ID, "page": ID, "x": 1, "y": 2});
    for (file, key, good) in [(MARKS_FILE, "marks", mark), (PINS_FILE, "pins", pin)] {
        let whole = read(file, &json!({key: [good]}));
        assert_eq!(whole, (1, Vec::new()), "{file}: all read");
        let damaged = read(file, &json!({key: [good, 7]}));
        assert_eq!(damaged, (1, vec![file.to_owned()]), "{file}: one lost");
    }
}
