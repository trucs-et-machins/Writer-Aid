//! Labels along the axis, in the vault's own calendar.
//!
//! Years, months, days (with their
//! weekday when there is room) or hours, picked by the zoom; and above them the larger
//! unit they belong to. Pure, so tested without a browser.

use wa_domain::{CalendarDate, MAX_DAY, StoryCalendar, plain_day};

use self::num::{count, day, hour, nice, tick, whole};

/// Most ticks one row ever holds.
const MOST: usize = 600;
/// Hour steps, finest first.
const HOURS: [i64; 4] = [1, 2, 3, 6];
/// Day steps inside a month.
const DAYS: [i64; 4] = [1, 2, 5, 10];
/// Month steps.
const MONTHS: [usize; 4] = [1, 2, 3, 6];
/// Pixels a day needs before its weekday is named.
const WEEKDAY_ROOM: f64 = 120.0;

/// One label on the axis.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// The day it marks (a fraction for a time of day).
    pub at: f64,
    /// What it reads.
    pub label: String,
}

/// Both rows of the axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ticks {
    /// The fine row: hours, days, months or years.
    pub minor: Vec<Tick>,
    /// The row above: the day, month or year they belong to.
    pub major: Vec<Tick>,
}

/// What the fine row counts in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Hours(i64),
    Days(i64),
    Months(usize),
    Years(i64),
}

/// The labels for days `from` to `to`, at `per_px` days per pixel.
pub fn ticks(calendar: &StoryCalendar, from: f64, to: f64, per_px: f64) -> Ticks {
    let limit = f64::from(i32::try_from(MAX_DAY).unwrap_or(i32::MAX));
    let (from, to) = (from.clamp(-limit, limit), to.clamp(-limit, limit));
    let (first, last) = (whole(from.floor()), whole(to.ceil()));
    let mut found = match unit(calendar, per_px) {
        Unit::Hours(step) => hours(calendar, first, last, step),
        Unit::Days(step) if calendar.year_days().is_some() => {
            days(calendar, (first, last), step, per_px)
        },
        Unit::Days(step) => plain(first, last, step),
        Unit::Months(step) => months(calendar, first, last, step),
        Unit::Years(step) => years(calendar, first, last, step),
    };
    let pad = to - from;
    found
        .minor
        .retain(|t| (from - pad..=to + pad).contains(&t.at));
    found.minor.truncate(MOST);
    found.major.truncate(MOST);
    found
}

/// The finest unit whose labels do not crowd each other.
fn unit(calendar: &StoryCalendar, per_px: f64) -> Unit {
    let fits = |days: f64, room: f64| days / per_px >= room;
    if let Some(step) = HOURS.iter().find(|h| fits(hour(**h), 52.0)) {
        return Unit::Hours(*step);
    }
    let Some(year) = calendar.year_days() else {
        return Unit::Days(nice((80.0 * per_px).ceil()));
    };
    if let Some(step) = DAYS.iter().find(|d| fits(day(**d), 34.0)) {
        return Unit::Days(*step);
    }
    let month = day(year) / count(calendar.months.len()).max(1.0);
    let widest = calendar
        .months
        .iter()
        .map(|m| m.name.len())
        .max()
        .unwrap_or(8);
    let room = count(widest).mul_add(7.5, 24.0);
    let steps = MONTHS.iter().filter(|m| **m < calendar.months.len().max(2));
    if let Some(step) = steps.clone().find(|m| fits(month * count(**m), room)) {
        return Unit::Months(*step);
    }
    let year_room = count(calendar.year_name(calendar.first_year).len()).mul_add(7.5, 24.0);
    Unit::Years(nice((year_room * per_px / day(year)).ceil()))
}

/// Every `step` hours, under the name of their day.
fn hours(calendar: &StoryCalendar, first: i64, last: i64, step: i64) -> Ticks {
    let mut found = Ticks::default();
    for d in first..=last {
        found.major.push(tick(day(d), calendar.day_name(d)));
        for h in (0..24).step_by(usize::try_from(step).unwrap_or(1)) {
            found
                .minor
                .push(tick(day(d) + hour(h), format!("{h:02}:00")));
        }
        if found.minor.len() > MOST {
            break;
        }
    }
    found
}

/// Days of each month, every `step` from the first, under the month's name.
fn days(calendar: &StoryCalendar, (first, last): (i64, i64), step: i64, per_px: f64) -> Ticks {
    let named = !calendar.weekdays.is_empty() && step == 1 && 1.0 / per_px >= WEEKDAY_ROOM;
    let mut found = Ticks::default();
    for (start, date, length) in month_starts(calendar, first, last) {
        let title = format!(
            "{}, {}",
            calendar.month_name(date.month),
            calendar.year_name(date.year)
        );
        found.major.push(tick(day(start), title));
        for of_month in (1..=i64::from(length)).step_by(usize::try_from(step).unwrap_or(1)) {
            let at = start + of_month - 1;
            let label = match calendar.weekday(at).filter(|_| named) {
                Some(weekday) => format!("{weekday} {of_month}"),
                None => of_month.to_string(),
            };
            found.minor.push(tick(day(at), label));
        }
    }
    found
}

/// "Day 12" every `step` days, for a calendar without months.
fn plain(first: i64, last: i64, step: i64) -> Ticks {
    let step = step.max(1);
    let mut found = Ticks::default();
    let mut at = first.div_euclid(step) * step;
    while at <= last && found.minor.len() < MOST {
        found
            .minor
            .push(tick(day(at), format!("Day {}", plain_day(at))));
        at += step;
    }
    found
}

/// Every `step` months from the first of the year, under the year's name.
fn months(calendar: &StoryCalendar, first: i64, last: i64, step: usize) -> Ticks {
    let mut found = Ticks::default();
    for (start, date, _) in month_starts(calendar, first, last) {
        if date.month == 0 {
            found
                .major
                .push(tick(day(start), calendar.year_name(date.year)));
        }
        if date.month % step.max(1) == 0 {
            found
                .minor
                .push(tick(day(start), calendar.month_name(date.month)));
        }
    }
    found
}

/// Years whose number divides by `step`.
fn years(calendar: &StoryCalendar, first: i64, last: i64, step: i64) -> Ticks {
    let step = step.max(1);
    let (Some(a), Some(b)) = (calendar.date(first), calendar.date(last)) else {
        return Ticks::default();
    };
    let mut found = Ticks::default();
    let mut year = a.year.div_euclid(step) * step;
    while year <= b.year && found.minor.len() < MOST {
        if let Some(start) = calendar.day(CalendarDate {
            year,
            month: 0,
            day: 1,
        }) {
            found.minor.push(tick(day(start), calendar.year_name(year)));
        }
        year += step;
    }
    found
}

/// Months touching days `first` to `last`: their first day, date and length.
fn month_starts(calendar: &StoryCalendar, first: i64, last: i64) -> Vec<(i64, CalendarDate, u32)> {
    let (Some(a), Some(b)) = (calendar.date(first), calendar.date(last)) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for year in a.year..=b.year {
        for (month, entry) in calendar.months.iter().enumerate() {
            let date = CalendarDate {
                year,
                month,
                day: 1,
            };
            let Some(start) = calendar.day(date) else {
                continue;
            };
            if start + i64::from(entry.days) > first && start <= last {
                found.push((start, date, entry.days));
            }
        }
        if found.len() > MOST {
            break;
        }
    }
    found
}

mod num;
#[cfg(test)]
mod tests;
