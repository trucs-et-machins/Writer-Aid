//! Every action on a fact, and saving one over the form as it is at Save.

use wa_api::EditableMeta;
use wa_domain::{Extra, FieldChange, FieldKey, FieldValue, StoryMoment};

use super::{BACK_EARLY, BACK_LATE, Fact, Refused, SAY_WHAT, Since, save};

fn text(text: &str) -> FieldValue {
    FieldValue::Text(text.to_owned())
}

fn since(day: i64) -> Since {
    Since {
        at: StoryMoment::on(day),
        scene: None,
    }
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

#[test]
fn a_change_starts_with_the_value_there_is_or_moves_it() {
    let blue = fact(Some("blue"), &[]);
    let first = blue.clone().add(since(5), Some(text("grey")), None);
    assert_eq!(first, Ok(fact(Some("blue"), &[(5, Some("grey"))])));
    let later = blue.clone().only_later(since(5), None);
    assert_eq!(later, Ok(fact(None, &[(5, Some("blue"))])));
    let gone = blue.only_later(since(5), Some(since(7)));
    assert_eq!(gone, Ok(fact(None, &[(5, Some("blue")), (7, None)])));
    let nothing = fact(None, &[]).add(since(5), None, None);
    assert_eq!(nothing, Err(SAY_WHAT), "unknown stays unknown");
}

#[test]
fn back_again_returns_to_what_held_between_the_change_and_the_next() {
    let held = fact(Some("free"), &[(3, Some("hunted")), (20, Some("dead"))]);
    let jail = |back| {
        held.clone()
            .add(since(10), Some(text("in prison")), Some(since(back)))
    };
    let days = [
        (3, Some("hunted")),
        (10, Some("in prison")),
        (15, Some("hunted")),
        (20, Some("dead")),
    ];
    assert_eq!(jail(15), Ok(fact(Some("free"), &days)));
    assert_eq!(jail(10), Err(BACK_EARLY), "the same day");
    assert_eq!(jail(20), Err(BACK_LATE), "the day of the next change");
    let edited = held
        .clone()
        .edit(0, since(3), Some(text("sought")), Some(since(4)));
    let sought = [(3, Some("sought")), (4, Some("free")), (20, Some("dead"))];
    assert_eq!(edited, Ok(fact(Some("free"), &sought)));
}

#[test]
fn an_edit_moves_the_change_and_keeps_what_this_version_does_not_know() {
    let mut held = fact(Some("a"), &[(3, Some("b")), (5, Some("c"))]);
    held.changes[0].extra.insert("later".to_owned(), 1.into());
    held.changes[0]
        .from
        .extra
        .insert("zone".to_owned(), 2.into());
    let moved = held
        .clone()
        .edit(0, since(8), Some(text("d")), None)
        .unwrap();
    let days: Vec<i64> = moved.changes.iter().map(|change| change.from.day).collect();
    assert_eq!(days, [5, 8]);
    assert_eq!(moved.changes[1].extra, held.changes[0].extra);
    assert_eq!(moved.changes[1].from.extra, held.changes[0].from.extra);
    let same_day = fact(None, &[(3, Some("b")), (3, Some("c"))]);
    let edited = same_day.edit(0, since(3), Some(text("x")), None);
    assert_eq!(
        edited,
        Ok(fact(None, &[(3, Some("x")), (3, Some("c"))])),
        "in place"
    );
}

#[test]
fn a_time_without_a_clock_value_keeps_the_order_of_the_day() {
    let at = |time: &str| {
        let mut at = since(3);
        time.clone_into(&mut at.at.time);
        at
    };
    let mut held = fact(Some("blue"), &[(3, Some("grey")), (3, Some("red"))]);
    held.changes[0].from = at("evening").at;
    held.changes[1].from = at("night").at;
    let later = |time: &str| {
        let edited = held.clone().edit(0, at(time), Some(text("grey")), None);
        edited.unwrap().changes[1].value.clone()
    };
    assert_eq!(later(""), Some(text("red")), "no time");
    assert_eq!(later("after supper"), Some(text("red")), "words");
    assert_eq!(
        later("23:00"),
        Some(text("grey")),
        "a later clock time moves it"
    );
}

#[test]
fn undo_puts_back_exactly_the_change_removed() {
    let held = fact(Some("a"), &[(3, Some("b")), (3, Some("c")), (5, None)]);
    for at in 0..3 {
        let (left, gone) = held.clone().remove(at).unwrap();
        assert_eq!(left.changes.len(), 2);
        assert_eq!(left.restore(at, gone), held, "change {at}");
    }
    assert_eq!(held.clone().remove(3), None);
    let (left, gone) = held.remove(2).unwrap();
    let mut other = left;
    other.changes.clear();
    let other = other.add(since(9), Some(text("z")), None).unwrap();
    let back = other.restore(2, gone);
    assert_eq!(
        back,
        fact(Some("a"), &[(5, None), (9, Some("z"))]),
        "by its day"
    );
}

#[test]
fn nothing_is_saved_over_a_fact_that_changed_meanwhile() {
    let key = FieldKey::new("eyes").unwrap();
    let mut meta = EditableMeta::default();
    meta.fields.insert(key.clone(), text("blue"));
    let seen = Fact::of(&meta, &key);
    let grey = |fact: Fact| fact.add(since(5), Some(text("grey")), None);
    for elsewhere in ["start", "change"] {
        let mut now = meta.clone();
        if elsewhere == "start" {
            now.fields.insert(key.clone(), text("green"));
        } else {
            let later = vec![change(2, Some("red"))];
            now.field_changes.insert(key.clone(), later);
        }
        let before = now.clone();
        let refused = save(&mut now, &key, &seen, grey);
        assert_eq!((refused, now), (Err(Refused::Changed), before));
    }
    meta.title = "Renamed elsewhere".to_owned();
    save(&mut meta, &key, &seen, grey).unwrap();
    assert_eq!(
        meta.title, "Renamed elsewhere",
        "only the fact is looked at"
    );
    assert_eq!(meta.field_changes[&key], [change(5, Some("grey"))]);
    let changed = Fact::of(&meta, &key);
    save(&mut meta, &key, &changed, |fact| {
        Ok(fact.remove(0).unwrap().0)
    })
    .unwrap();
    assert!(meta.field_changes.is_empty(), "no empty list is left");
    let left = Fact::of(&meta, &key);
    save(&mut meta, &key, &left, |fact| Ok(fact.with_start(None))).unwrap();
    assert!(meta.fields.is_empty(), "nothing known");
}
