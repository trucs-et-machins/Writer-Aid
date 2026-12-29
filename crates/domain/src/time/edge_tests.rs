use super::{DayKey, Timestamp};

const DAY: i64 = 86_400_000;

/// Dates and their days from 1970-01-01, worked out outside this crate.
const KNOWN: [(&str, i32); 13] = [
    ("0001-01-01", -719_162),
    ("1900-02-28", -25_509),
    ("1900-03-01", -25_508),
    ("1969-12-31", -1),
    ("1970-01-01", 0),
    ("1999-12-31", 10_956),
    ("2000-02-29", 11_016),
    ("2000-03-01", 11_017),
    ("2024-02-29", 19_782),
    ("2024-03-01", 19_783),
    ("2100-02-28", 47_540),
    ("2100-03-01", 47_541),
    ("9999-12-31", 2_932_896),
];

#[test]
fn known_dates_are_written_read_and_counted_as_the_calendar_has_them() {
    for (date, days) in KNOWN {
        let midnight = Timestamp::from_millis(i64::from(days) * DAY);
        let text = format!("{date}T00:00:00.000Z");
        assert_eq!(midnight.to_iso().as_deref(), Some(text.as_str()));
        assert_eq!(Timestamp::parse_iso(&text), Some(midnight), "{date}");
        assert_eq!(midnight.day(0).get(), days, "{date}");
    }
}

#[test]
fn an_instant_too_far_for_a_day_number_is_the_last_day_on_its_side() {
    for (millis, day) in [(i64::MAX, i32::MAX), (i64::MIN, i32::MIN)] {
        assert_eq!(Timestamp::from_millis(millis).day(0), DayKey::new(day));
    }
}

#[test]
fn decimals_of_a_second_count_by_their_place() {
    for (decimals, millis) in [
        ("5", 500),
        ("05", 50),
        ("50", 500),
        ("005", 5),
        ("250", 250),
    ] {
        let read = Timestamp::parse_iso(&format!("1970-01-01T00:00:00.{decimals}Z"));
        assert_eq!(read, Some(Timestamp::from_millis(millis)), ".{decimals}");
    }
}

#[test]
fn the_last_second_of_a_day_is_read_and_anything_past_or_extra_is_refused() {
    let last = Timestamp::from_millis(DAY - 1000);
    assert_eq!(Timestamp::parse_iso("1970-01-01T23:59:59Z"), Some(last));
    for bad in [
        "1970-01-01T24:00:00Z",
        "1970-01-01T23:60:00Z",
        "1970-01-01T23:59:60Z",
        "1970-01-01-01T00:00:00Z",
        "1970-01-01T00:00:00:00Z",
        "1970-+1-01T00:00:00Z",
        "11970-01-01T00:00:00Z",
        "1970--01T00:00:00Z",
    ] {
        assert_eq!(Timestamp::parse_iso(bad), None, "{bad}");
    }
}
