use std::collections::BTreeSet;

use proptest::prelude::{Strategy, prop};
use proptest::{prop_assert_eq, proptest};

use super::{FieldChange, add_change, fact_at};
use crate::page::{Extra, FieldValue};
use crate::story_date::StoryMoment;

/// Hours in a day of the oracle.
const HOURS: i64 = 3;

fn change(day: i64, time: &str, value: i64) -> FieldChange {
    let mut from = StoryMoment::on(day);
    time.clone_into(&mut from.time);
    FieldChange {
        from,
        value: Some(FieldValue::Number(value)),
        scene: None,
        extra: Extra::new(),
    }
}

fn number(value: Option<&FieldValue>) -> i64 {
    match value {
        Some(FieldValue::Number(number)) => *number,
        _ => -1,
    }
}

/// Every hour each change could fall on, in the order of the list.
fn worlds(days: &[i64]) -> Vec<Vec<i64>> {
    days.iter().fold(vec![Vec::new()], |worlds, day| {
        let longer = worlds.iter().flat_map(|world| {
            let hours = day * HOURS..(day + 1) * HOURS;
            let earliest = world.last().copied().unwrap_or(i64::MIN);
            hours
                .filter(move |hour| *hour >= earliest)
                .map(|hour| world.iter().copied().chain([hour]).collect())
        });
        longer.collect()
    })
}

/// Every value that is true at some hour of the scene, in some world.
fn possible(days: &[i64], first: i64, last: i64) -> BTreeSet<i64> {
    let mut found = BTreeSet::new();
    for world in worlds(days) {
        for hour in first * HOURS..(last + 1) * HOURS {
            let mut held = -1;
            for (value, at) in (0_i64..).zip(&world) {
                if *at < hour {
                    held = value;
                } else if *at == hour {
                    found.insert(value);
                }
            }
            found.insert(held);
        }
    }
    found
}

proptest! {
    #[test]
    fn a_scene_shows_every_possible_value_and_no_other(
        mut days in prop::collection::vec(0_i64..5, 0..5),
        (first, length) in (0_i64..5).prop_flat_map(|first| (0..=0_i64.max(first), 0_i64..3)),
    ) {
        days.sort_unstable();
        let changes: Vec<FieldChange> = (0_i64..)
            .zip(&days)
            .map(|(value, day)| change(*day, "", value))
            .collect();
        let last = first + length;
        let seen = fact_at(None, &changes, (first, last));
        let mut shown: BTreeSet<i64> =
            seen.during.iter().map(|change| number(change.value.as_ref())).collect();
        shown.insert(number(seen.before));
        prop_assert_eq!(shown, possible(&days, first, last));
    }
}

#[test]
fn a_list_out_of_order_reads_by_day() {
    let changes = [change(9, "", 2), change(3, "", 1)];
    let start = FieldValue::Number(0);
    let at = |day| number(fact_at(Some(&start), &changes, (day, day)).before);
    assert_eq!([at(3), at(4), at(9), at(10)], [0, 1, 1, 2]);
}

#[test]
fn no_value_means_nothing_known_from_then_on() {
    let mut lost = change(3, "", 0);
    lost.value = None;
    let start = FieldValue::Number(5);
    assert_eq!(fact_at(Some(&start), &[lost], (4, 4)).before, None);
}

#[test]
fn a_change_is_added_in_story_order() {
    let mut list = vec![change(9, "evening", 1), change(3, "", 2)];
    add_change(&mut list, change(9, "", 3));
    add_change(&mut list, change(9, "morning", 4));
    add_change(&mut list, change(1, "", 5));
    let order: Vec<i64> = list.iter().map(|it| number(it.value.as_ref())).collect();
    assert_eq!(order, [5, 2, 4, 1, 3], "by day, then clock, then as added");
}

#[test]
fn a_stored_change_keeps_unknown_keys_and_writes_no_empty_ones() {
    let stored = r#"{"from":{"day":4},"later":[1]}"#;
    let read: FieldChange = serde_json::from_str(stored).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), stored);
}
