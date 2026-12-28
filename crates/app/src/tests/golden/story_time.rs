//! Story time in a fixture: dates, the calendar, and facts by story date.

use serde_json::{Value, json};

use super::cases::{id, meta, page};

/// Story time (from `format-2-c`): page 1 is dated, page 20 is a character with a life
/// span, and page 19 holds the story calendar. Its sheet changes at story dates (from
/// `format-2-k`): to every type of value and to nothing, tied to a scene and not.
pub(super) fn add(all: &mut Vec<Value>) {
    all[0]["meta"]["story_date"] = json!({"start": {"day": 4512, "time": "dawn", "later": 11},
        "later": {"deep": [11]}});
    let mut calendar = meta("calendar", None);
    calendar["title"] = json!("Story calendar");
    calendar["calendar"] = json!({"months": [{"name": "Thaw", "days": 30, "later": 12},
        {"name": "", "days": 1}], "weekdays": ["Moonday", "Tideday"], "first_year": -3,
        "year_format": "Year # of the Tide", "later": 12});
    let mut character = meta("character", None);
    character["story_date"] = json!({"start": {"day": -9000},
        "end": {"day": 9000, "time": "23:59"}});
    character["fields"] = json!({"text": {"type": "text", "value": "blue"}});
    character["field_changes"] = changes();
    all.extend([page(19, &calendar), page(20, &character)]);
}

/// Facts by story date (ADR 0038).
pub(super) fn changes() -> Value {
    let values = [
        json!({"type": "text", "value": "grey"}),
        json!({"type": "number", "value": -5}),
        json!({"type": "choice", "value": "x"}),
        json!({"type": "links", "value": [id(1), id(2)]}),
    ];
    let mut text: Vec<Value> = (5000..)
        .zip(values)
        .map(|(day, value)| json!({"from": {"day": day}, "value": value}))
        .collect();
    text.push(json!({"from": {"day": 6000, "time": "after supper", "later": 13}, "later": 13}));
    let link = json!({"from": {"day": 4512, "time": "dawn"}, "scene": id(1),
        "value": {"type": "link", "value": id(1)}, "later": {"deep": [13]}});
    json!({"text": text, "link": [link]})
}
