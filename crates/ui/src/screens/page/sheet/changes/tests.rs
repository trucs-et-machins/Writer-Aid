//! Words and paths, moved scenes, and the first choice of a sheet.

use wa_api::{EditableMeta, PageSummary, TimelineEntry, TitleEntry};
use wa_domain::{
    Extra, FieldChange, FieldKey, FieldValue, KindKey, PageId, StoryCalendar, StoryDate,
    StoryMoment,
};

use super::act::Fact;
use super::{Moved, answered, first_choice, fits, line, moved, path, words};

fn text(text: &str) -> FieldValue {
    FieldValue::Text(text.to_owned())
}

fn id(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

fn change(day: i64, value: Option<&str>) -> FieldChange {
    FieldChange {
        from: StoryMoment::on(day),
        value: value.map(text),
        scene: None,
        extra: Extra::new(),
    }
}

fn fact(start: Option<&str>, changes: &[(i64, Option<&str>)]) -> Fact {
    Fact {
        start: start.map(text),
        changes: changes
            .iter()
            .map(|(day, value)| change(*day, *value))
            .collect(),
    }
}

fn scene(n: u8, first: i64, last: i64) -> TimelineEntry {
    let mut date = StoryDate::on(first);
    date.end = (last > first).then(|| StoryMoment::on(last));
    TimelineEntry {
        page: PageSummary {
            id: id(n),
            title: "The fire".to_owned(),
            kind: KindKey::new("scene").unwrap(),
            status: None,
            synopsis: String::new(),
            words: 0,
            updated: wa_domain::Timestamp::from_millis(0),
        },
        when: date.name(&StoryCalendar::default()),
        date,
        gap: None,
    }
}

fn titles() -> Vec<TitleEntry> {
    vec![TitleEntry {
        id: id(1),
        title: "Port Vale".to_owned(),
        kind: KindKey::new("place").unwrap(),
        aliases: Vec::new(),
    }]
}

#[test]
fn a_page_that_is_not_here_still_reads() {
    let titles = titles();
    let read = |value: &FieldValue| words(value, &titles);
    assert_eq!(read(&FieldValue::Link(id(1))).as_deref(), Some("Port Vale"));
    assert_eq!(
        read(&FieldValue::Link(id(9))).as_deref(),
        Some("(missing or in the trash)")
    );
    assert_eq!(
        read(&FieldValue::Links(vec![id(9), id(1)])).as_deref(),
        Some("(missing or in the trash), Port Vale")
    );
    assert_eq!(read(&text("  ")), None, "blank");
    assert_eq!(read(&FieldValue::Number(3)).as_deref(), Some("3"));
}

#[test]
fn a_path_reads_every_value_in_story_order() {
    let read = |fact: &Fact| path(fact.start.as_ref(), &fact.changes, &[]);
    let one = fact(Some("blue"), &[(9, None), (4, Some("grey"))]);
    assert_eq!(read(&one).as_deref(), Some("blue → grey → nothing known"));
    let later = fact(None, &[(4, Some("grey"))]);
    assert_eq!(read(&later).as_deref(), Some("nothing known → grey"));
    assert_eq!(read(&fact(Some("blue"), &[])).as_deref(), Some("blue"));
    assert_eq!(read(&fact(None, &[])), None);
    let mut at = change(3, Some("grey"));
    at.from.time = "evening".to_owned();
    let said = line(&at, &StoryCalendar::default(), &[]);
    assert_eq!(said, "grey, from Day 4 · evening");
    let sentence = |said: &str| line(&change(3, Some(said)), &StoryCalendar::default(), &[]);
    assert_eq!(
        sentence("To rest."),
        "To rest, from Day 4",
        "no full stop inside"
    );
    assert_eq!(sentence("To rest..."), "To rest..., from Day 4");
}

#[test]
fn a_scene_that_left_the_day_offers_its_date_between_the_neighbours() {
    let mut held = fact(None, &[(3, Some("a")), (6, Some("b")), (9, Some("c"))]);
    held.changes[1].scene = Some(id(5));
    let at = |first, last| moved(&held.changes[1], &[scene(5, first, last)]);
    assert_eq!(at(6, 6), None, "still there");
    assert_eq!(at(4, 8), None, "still covers it");
    let expected = Moved {
        title: "The fire".to_owned(),
        when: "Day 8".to_owned(),
        date: StoryDate::on(7),
    };
    assert_eq!(at(7, 7), Some(expected));
    assert_eq!(
        moved(&held.changes[1], &[]),
        None,
        "undated or in the trash"
    );
    assert_eq!(moved(&held.changes[0], &[scene(5, 1, 1)]), None, "no scene");
    let fit = |first, last| fits(&held, 1, &scene(5, first, last).date);
    assert!(fit(7, 7) && fit(4, 4) && fit(8, 30), "a day between");
    assert!(
        !fit(3, 3) && !fit(9, 9) && !fit(12, 14),
        "on a neighbour or past it"
    );
}

#[test]
fn a_choice_that_changes_heads_the_sheet_with_all_its_values() {
    let mut meta = EditableMeta::default();
    let (age, role) = (
        FieldKey::new("age").unwrap(),
        FieldKey::new("role").unwrap(),
    );
    let _none = meta.fields.insert(age.clone(), FieldValue::Number(4));
    assert_eq!(first_choice(&meta, &[]), None);
    let mut later = change(3, None);
    later.value = Some(FieldValue::Choice("Antagonist".to_owned()));
    let _none = meta.field_changes.insert(role.clone(), vec![later]);
    assert_eq!(
        first_choice(&meta, &[]).as_deref(),
        Some("nothing known → Antagonist")
    );
    assert!(answered(&meta, &role) && answered(&meta, &age));
    let _none = meta.field_changes.insert(role.clone(), Vec::new());
    assert!(!answered(&meta, &role), "an empty list says nothing");
}
