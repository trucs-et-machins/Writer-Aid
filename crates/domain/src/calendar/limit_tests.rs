use super::{CalendarDate, Month, StoryCalendar};
use crate::page::Extra;

const FARTHEST: i64 = 1_000_000_000;

fn with_months(count: usize, days: u32) -> StoryCalendar {
    let month = Month {
        name: "Thaw".to_owned(),
        days,
        extra: Extra::new(),
    };
    StoryCalendar {
        months: vec![month; count],
        ..StoryCalendar::default()
    }
}

fn with_week(count: usize) -> StoryCalendar {
    StoryCalendar {
        weekdays: vec!["Moonday".to_owned(); count],
        ..with_months(1, 30)
    }
}

fn starting(first_year: i64) -> StoryCalendar {
    StoryCalendar {
        first_year,
        ..with_months(1, 30)
    }
}

#[test]
fn a_calendar_is_usable_up_to_each_limit_and_refused_one_past_it() {
    for (what, at_limit, past) in [
        ("months", with_months(100, 30), with_months(101, 30)),
        (
            "longest month",
            with_months(1, 10_000),
            with_months(1, 10_001),
        ),
        ("shortest month", with_months(1, 1), with_months(1, 0)),
        ("weekdays", with_week(100), with_week(101)),
        (
            "late first year",
            starting(FARTHEST),
            starting(FARTHEST + 1),
        ),
        (
            "early first year",
            starting(-FARTHEST),
            starting(-FARTHEST - 1),
        ),
    ] {
        assert_eq!(at_limit.problem(), None, "{what}: at the limit");
        assert!(at_limit.date(0).is_some(), "{what}: dates read");
        assert!(past.problem().is_some(), "{what}: one past");
        assert_eq!(past.date(0), None, "{what}: no dates");
    }
}

#[test]
fn days_have_dates_up_to_a_billion_either_way() {
    let calendar = with_months(12, 30);
    for day in [FARTHEST, -FARTHEST] {
        let date = calendar.date(day).unwrap();
        assert_eq!(calendar.day(date), Some(day), "{day}");
        assert_eq!(calendar.date(day + day.signum()), None, "past {day}");
    }
}

#[test]
fn a_day_the_month_does_not_have_is_refused() {
    let calendar = with_months(2, 30);
    let of_month = |day| {
        calendar.day(CalendarDate {
            year: 1,
            month: 0,
            day,
        })
    };
    assert_eq!([1, 30].map(of_month), [Some(0), Some(29)], "first and last");
    assert_eq!([0, 31].map(of_month), [None, None], "either side");
}

#[test]
fn a_calendar_without_weekdays_names_days_without_one() {
    assert_eq!(with_months(2, 30).day_name(30), "1 Thaw, Year 1");
}
