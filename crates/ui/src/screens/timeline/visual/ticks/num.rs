//! Small number helpers for the axis: round steps and exact conversions.

use wa_domain::MAX_DAY;

use super::Tick;

/// The smallest of 1, 2, 5, 10, 20, 50… at least `least`.
pub(super) fn nice(least: f64) -> i64 {
    let mut step = 1_i64;
    loop {
        for times in [1, 2, 5] {
            if count_i(step * times) >= least {
                return step * times;
            }
        }
        if step > MAX_DAY {
            return step;
        }
        step *= 10;
    }
}

/// A label at day `at`.
pub(super) const fn tick(at: f64, label: String) -> Tick {
    Tick { at, label }
}

/// A whole number of days, as an integer.
pub(super) fn whole(days: f64) -> i64 {
    format!("{days:.0}").parse().unwrap_or(0)
}

/// Days as a float.
pub(super) fn day(days: i64) -> f64 {
    count_i(days)
}

/// Hours as a fraction of a day.
pub(super) fn hour(hours: i64) -> f64 {
    count_i(hours) / 24.0
}

/// A count as a float.
pub(super) fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

fn count_i(n: i64) -> f64 {
    f64::from(i32::try_from(n).unwrap_or(if n < 0 { i32::MIN } else { i32::MAX }))
}
