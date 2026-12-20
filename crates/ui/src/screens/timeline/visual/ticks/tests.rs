use wa_domain::{Extra, Month, StoryCalendar};

use super::{Tick, ticks};

/// Thaw (30 days) and Ember (10): a year of 40 days, from Year 300.
fn tide() -> StoryCalendar {
    let month = |name: &str, days| Month {
        name: name.to_owned(),
        days,
        extra: Extra::new(),
    };
    StoryCalendar {
        months: vec![month("Thaw", 30), month("Ember", 10)],
        weekdays: vec!["Moonday".to_owned(), "Tideday".to_owned()],
        first_year: 300,
        year_format: "Year # of the Tide".to_owned(),
        extra: Extra::new(),
    }
}

fn labels(row: &[Tick]) -> Vec<&str> {
    row.iter().map(|t| t.label.as_str()).collect()
}

#[test]
fn close_in_the_axis_reads_hours_under_the_day() {
    let found = ticks(&tide(), 41.0, 41.5, 1.0 / 1_440.0);
    assert_eq!(&labels(&found.minor)[..3], ["00:00", "01:00", "02:00"]);
    assert!(
        (found.minor[1].at - (41.0 + 1.0 / 24.0)).abs() < 1e-9,
        "an hour in"
    );
    assert_eq!(found.major[0].label, "Tideday 2 Thaw, Year 301 of the Tide");
}

#[test]
fn days_carry_their_weekday_when_there_is_room() {
    let wide = ticks(&tide(), 40.0, 43.0, 1.0 / 150.0);
    assert_eq!(
        labels(&wide.minor)[..4],
        ["Moonday 1", "Tideday 2", "Moonday 3", "Tideday 4"]
    );
    assert_eq!(wide.major[0].label, "Thaw, Year 301 of the Tide");
    let narrow = ticks(&tide(), 40.0, 80.0, 1.0 / 40.0);
    assert_eq!(&labels(&narrow.minor)[..3], ["1", "2", "3"]);
    assert!(labels(&narrow.major).contains(&"Ember, Year 301 of the Tide"));
}

#[test]
fn further_out_months_then_years() {
    let months = ticks(&tide(), 0.0, 120.0, 0.3);
    assert_eq!(&labels(&months.minor)[..3], ["Thaw", "Ember", "Thaw"]);
    assert_eq!(months.major[1].label, "Year 301 of the Tide");
    assert!(
        (months.minor[1].at - 30.0).abs() < 1e-9,
        "Ember starts on day 30"
    );
    let years = ticks(&tide(), 0.0, 4_000.0, 4.0);
    assert!(labels(&years.minor).iter().all(|l| l.starts_with("Year ")));
    let numbers: Vec<i64> = years
        .minor
        .iter()
        .filter_map(|t| t.label.split(' ').nth(1)?.parse().ok())
        .collect();
    assert!(
        numbers
            .windows(2)
            .all(|w| w[1] - w[0] == numbers[1] - numbers[0]),
        "even steps"
    );
    assert!(
        numbers.iter().all(|y| y % (numbers[1] - numbers[0]) == 0),
        "round years"
    );
}

#[test]
fn a_calendar_without_months_counts_days() {
    let plain = StoryCalendar::default();
    let found = ticks(&plain, -3.0, 30.0, 1.0 / 20.0);
    assert_eq!(
        labels(&found.minor)[..3],
        ["Day -5", "Day 1", "Day 6"],
        "day 0 reads Day 1"
    );
    let far = ticks(&plain, 0.0, 100_000.0, 100.0);
    assert!(far.minor.len() < 200, "never crowded: {}", far.minor.len());
    assert!(
        ticks(&plain, -1e12, 1e12, 3_650.0).minor.len() <= 600,
        "bounded"
    );
}
