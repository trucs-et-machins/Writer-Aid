use super::{StoryDate, StoryMoment, minutes};
use crate::calendar::StoryCalendar;

fn moment(day: i64, time: &str) -> StoryMoment {
    StoryMoment {
        time: time.to_owned(),
        ..StoryMoment::on(day)
    }
}

#[test]
fn a_clock_time_is_only_digits_within_the_day() {
    for (time, minute) in [("0:00", 0), ("09:59", 599), ("23:59", 1439)] {
        assert_eq!(minutes(time), Some(minute), "{time}");
    }
    for odd in [
        "7:60", "24:00", "+7:05", "7:+5", ":05", "7:", "007:05", "7:005",
    ] {
        assert_eq!(minutes(odd), None, "{odd}");
    }
}

#[test]
fn a_range_names_its_last_day_only_when_it_is_another_day() {
    for (end, name) in [
        (moment(0, ""), "Day 1 · dawn"),
        (moment(0, "noon"), "Day 1 · dawn – noon"),
        (moment(2, ""), "Day 1 · dawn – Day 3"),
        (moment(2, "noon"), "Day 1 · dawn – Day 3 · noon"),
    ] {
        let date = StoryDate {
            start: moment(0, "dawn"),
            end: Some(end),
            ..StoryDate::on(0)
        };
        assert_eq!(date.name(&StoryCalendar::default()), name);
    }
}
