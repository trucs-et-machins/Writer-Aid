//! Story time on screen: which day sits at the start of the axis and how many days one
//! pixel holds. Days are day numbers with the time of day as a fraction. Pure.

/// Closest zoom: two pixels a minute (a day is 2,880 pixels).
pub const CLOSEST: f64 = 1.0 / 2_880.0;
/// Farthest zoom: ten years of 365 days a pixel.
pub const FARTHEST: f64 = 3_650.0;
/// Room kept before the first and after the last scene when fitting, in pixels.
const MARGIN: f64 = 48.0;

/// The part of story time on the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The day at pixel 0 of the axis.
    pub start: f64,
    /// Days per pixel.
    pub per_px: f64,
}

impl Default for Span {
    fn default() -> Self {
        Self {
            start: 0.0,
            per_px: 0.1,
        }
    }
}

impl Span {
    /// Every day from `first` to `last` on an axis `length` pixels long.
    pub fn fit(first: f64, last: f64, length: f64) -> Self {
        let room = (-2.0_f64).mul_add(MARGIN, length).max(40.0);
        let days = (last - first).max(1.0);
        let per_px = (days / room).clamp(CLOSEST, FARTHEST);
        let middle = f64::midpoint(first, last);
        Self {
            start: (length / 2.0).mul_add(-per_px, middle),
            per_px,
        }
    }

    /// Centred on `day`, showing `days` across an axis `length` pixels long.
    pub fn around(day: f64, days: f64, length: f64) -> Self {
        let per_px = (days / length.max(40.0)).clamp(CLOSEST, FARTHEST);
        Self {
            start: (length / 2.0).mul_add(-per_px, day),
            per_px,
        }
    }

    /// Where `day` is on the axis, in pixels.
    pub fn px(self, day: f64) -> f64 {
        (day - self.start) / self.per_px
    }

    /// The day under pixel `px` of the axis.
    pub const fn day(self, px: f64) -> f64 {
        px.mul_add(self.per_px, self.start)
    }

    #[must_use]
    /// Moved by a drag of `px` pixels along the axis (later days come in from the end).
    pub fn pan(self, px: f64) -> Self {
        Self {
            start: px.mul_add(-self.per_px, self.start),
            ..self
        }
    }

    #[must_use]
    /// Zoomed in by `factor` (above 1) or out, the day under pixel `at` kept in place.
    pub fn zoom(self, factor: f64, at: f64) -> Self {
        if !(factor.is_finite() && factor > 0.0) {
            return self;
        }
        let per_px = (self.per_px / factor).clamp(CLOSEST, FARTHEST);
        let day = self.day(at);
        Self {
            start: at.mul_add(-per_px, day),
            per_px,
        }
    }

    /// Whether `from..to` (days) shows on an axis `length` pixels long.
    pub fn shows(self, from: f64, to: f64, length: f64) -> bool {
        to >= self.start && from <= self.day(length)
    }
}

/// Keeps a scroll across the lanes inside them: from 0 to what overflows the view.
pub fn clamp_scroll(scroll: f64, content: f64, view: f64) -> f64 {
    scroll.min(content - view).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::{CLOSEST, FARTHEST, Span, clamp_scroll};

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn days_and_pixels_map_both_ways() {
        let span = Span {
            start: 3_000.0,
            per_px: 0.5,
        };
        assert!(near(span.px(3_010.0), 20.0), "ten days, twenty pixels");
        assert!(near(span.day(20.0), 3_010.0), "and back");
        assert!(near(span.px(3_000.25), 0.5), "a time of day is a fraction");
    }

    #[test]
    fn fitting_shows_every_scene_inside_the_margins() {
        let span = Span::fit(3_058.0, 3_111.0, 1_000.0);
        assert!(
            span.px(3_058.0) >= 47.0 && span.px(3_111.0) <= 953.0,
            "{span:?}"
        );
        let one = Span::fit(10.0, 11.0, 800.0);
        assert!(near(one.px(10.5), 400.0), "a single day sits in the middle");
    }

    #[test]
    fn zooming_keeps_the_day_under_the_pointer_and_stops_at_the_ends() {
        let span = Span::fit(0.0, 100.0, 1_000.0);
        let before = span.day(300.0);
        let closer = span.zoom(4.0, 300.0);
        assert!(
            near(closer.day(300.0), before),
            "same day under the pointer"
        );
        assert!(near(closer.per_px, span.per_px / 4.0), "four times closer");
        assert!(near(span.zoom(1e12, 0.0).per_px, CLOSEST), "closest");
        assert!(near(span.zoom(1e-12, 0.0).per_px, FARTHEST), "farthest");
        assert_eq!(span.zoom(f64::NAN, 0.0), span, "nonsense ignored");
    }

    #[test]
    fn a_drag_moves_time_with_the_finger() {
        let span = Span {
            start: 100.0,
            per_px: 2.0,
        };
        assert!(
            near(span.pan(10.0).start, 80.0),
            "dragging right shows earlier days"
        );
        assert!(span.shows(90.0, 101.0, 50.0) && !span.shows(201.0, 300.0, 50.0));
        assert!(
            near(clamp_scroll(500.0, 400.0, 300.0), 100.0),
            "no further than the end"
        );
        assert!(
            near(clamp_scroll(-5.0, 100.0, 300.0), 0.0),
            "nor before the top"
        );
    }
}
