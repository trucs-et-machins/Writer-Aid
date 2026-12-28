use wa_domain::{CalendarDate, Extra, Month, StoryCalendar, StoryMoment};

use super::{Edit, moved};

#[test]
fn a_day_past_the_end_of_a_shorter_month_moves_to_its_last_day() {
    let month = |days| Month {
        name: String::new(),
        days,
        extra: Extra::new(),
    };
    let calendar = StoryCalendar {
        months: vec![month(30), month(5)],
        ..StoryCalendar::default()
    };
    let date = CalendarDate {
        year: 1,
        month: 1,
        day: 30,
    };
    assert_eq!(moved(&calendar, date), Some(34));
    assert_eq!(moved(&calendar, CalendarDate { month: 7, ..date }), None);
}

#[test]
fn a_change_leaves_the_rest_of_the_moment_alone() {
    let mut at = StoryMoment::on(4);
    Edit::Time("dusk".to_owned()).apply(&mut at);
    Edit::Day(9).apply(&mut at);
    assert_eq!((at.day, at.time.as_str()), (9, "dusk"));
}
