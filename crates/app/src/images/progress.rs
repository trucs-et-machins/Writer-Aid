//! How far one cleaning is, in percent: the parts are weighted by the measurements in
//! `docs/architecture/pictures.md`.

use std::cell::Cell;

/// Tells a reporter the percent of one cleaning: each value once, never going down, and 100 only
/// from [`Progress::finish`].
pub(crate) struct Progress<'a> {
    report: &'a dyn Fn(u8),
    last: Cell<u8>,
}

impl<'a> Progress<'a> {
    /// Progress of a cleaning that has just begun; `report` hears the percent.
    pub(crate) const fn new(report: &'a dyn Fn(u8)) -> Self {
        Self {
            report,
            last: Cell::new(0),
        }
    }

    /// The cleaning is at `percent`, at most 99.
    pub(crate) fn at(&self, percent: u8) {
        self.tell(percent.min(99));
    }

    /// `done` of `total` steps of the part that runs from `from` to `to` percent are done.
    pub(crate) fn within(&self, (from, to): (u8, u8), done: usize, total: usize) {
        let span = usize::from(to.saturating_sub(from));
        let part = done.min(total).saturating_mul(span) / total.max(1);
        self.at(from.saturating_add(u8::try_from(part).unwrap_or(0)));
    }

    /// One try of a part that may be tried again is over: half of what was left is done.
    pub(crate) fn closer(&self) {
        let last = self.last.get();
        self.at(last + (100 - last) / 2);
    }

    /// The cleaning is done.
    pub(crate) fn finish(&self) {
        self.tell(100);
    }

    fn tell(&self, percent: u8) {
        if percent > self.last.get() {
            self.last.set(percent);
            (self.report)(percent);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::Progress;

    /// Everything `steps` reported.
    fn heard(steps: impl FnOnce(&Progress<'_>)) -> Vec<u8> {
        let told = RefCell::new(Vec::new());
        let report = |percent| told.borrow_mut().push(percent);
        steps(&Progress::new(&report));
        told.into_inner()
    }

    #[test]
    fn a_percent_is_told_once_and_never_goes_down() {
        let told = heard(|progress| {
            for percent in [5, 5, 3, 9, 8, 9, 20] {
                progress.at(percent);
            }
        });
        assert_eq!(told, [5, 9, 20]);
    }

    #[test]
    fn a_part_fills_its_own_span() {
        let told = heard(|progress| {
            for done in 0..=1_000 {
                progress.within((10, 14), done, 1_000);
            }
            progress.within((14, 20), 1, 0);
        });
        assert_eq!(told, [10, 11, 12, 13, 14], "an empty part adds nothing");
    }

    #[test]
    fn many_tries_come_closer_and_only_the_end_is_100() {
        let told = heard(|progress| {
            progress.at(80);
            for _try in 0..20 {
                progress.closer();
            }
            progress.at(100);
            progress.finish();
            progress.finish();
        });
        assert_eq!(told, [80, 90, 95, 97, 98, 99, 100]);
    }
}
