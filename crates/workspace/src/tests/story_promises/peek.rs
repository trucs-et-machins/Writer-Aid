//! The peek card: which field stands in for a synopsis, and which lines are prose.

use serde_json::{Value, json};

use crate::tests::facts::{save, text};
use crate::tests::{create, fresh, ok, write};

#[test]
fn a_sheet_without_a_synopsis_shows_its_summary_then_its_description_then_its_text() {
    let mut ws = fresh();
    let place = create(&mut ws, "place", "Archive", &Value::Null);
    write(&mut ws, &place, "First words.");
    for (fields, summary, excerpt) in [
        (
            json!({"summary": text("S"), "description": text("D")}),
            "S",
            "",
        ),
        (
            json!({"summary": text(" "), "description": text(" D ")}),
            "D",
            "",
        ),
        (json!({"description": text("D")}), "D", ""),
        (
            json!({"description": text(" "), "mood": text("Damp")}),
            "",
            "First words.",
        ),
    ] {
        save(&mut ws, &place, |meta| meta["fields"] = fields.clone());
        let card = ok(&mut ws, "page.peek", json!({"id": place}));
        assert_eq!(
            (&card["summary"], &card["excerpt"]),
            (&json!(summary), &json!(excerpt))
        );
    }
}

#[test]
fn a_summary_that_changes_in_the_story_shows_every_value() {
    let mut ws = fresh();
    let place = create(&mut ws, "place", "Archive", &Value::Null);
    save(&mut ws, &place, |meta| {
        meta["fields"] = json!({"summary": text("Open")});
        meta["field_changes"] = json!({"summary": [{"from": {"day": 3}, "value": text("Shut")}]});
    });
    let card = ok(&mut ws, "page.peek", json!({"id": place}));
    assert_eq!(card["summary"], "Open → Shut (from Day 4)");
}

#[test]
fn scene_breaks_are_skipped_and_one_word_is_prose() {
    let mut ws = fresh();
    let note = create(&mut ws, "note", "Tides", &Value::Null);
    for rule in ["___", "_ _ _", "----", "* * *"] {
        write(
            &mut ws,
            &note,
            &format!("{rule}\nHush.\n{rule}\nRain.\nMore."),
        );
        let card = ok(&mut ws, "page.peek", json!({"id": note}));
        assert_eq!(card["excerpt"], "Hush. Rain.", "{rule}");
    }
}

#[test]
fn a_private_comment_over_several_lines_never_shows_and_hides_no_prose() {
    let mut ws = fresh();
    let note = create(&mut ws, "note", "Tides", &Value::Null);
    let private = "%%Private one.\nPrivate two.\nPrivate three.%%";
    for body in [
        format!("{private} Rain fell.\nMore rain."),
        format!("Rain %%twice?%%fell.\n{private}\nMore rain."),
        "Rain fell.\nMore rain.\n%%Never closed.\nPrivate.".to_owned(),
    ] {
        write(&mut ws, &note, &body);
        let card = ok(&mut ws, "page.peek", json!({"id": note}));
        assert_eq!(card["excerpt"], "Rain fell. More rain.", "{body}");
    }
}
