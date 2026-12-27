//! What one cleaning reports: percents that only go up, 100 at the end and only then.

use std::cell::RefCell;

use super::super::output::fit_jpeg;
use super::super::progress::Progress;
use super::super::{Channels, Picture, Refusal, ingest};
use super::build::{jpeg_rgb, png_rgba};

/// Cleans `bytes`; the outcome and every percent reported.
fn heard(bytes: Vec<u8>) -> (Result<(), Refusal>, Vec<u8>) {
    let told = RefCell::new(Vec::new());
    let outcome = ingest(bytes, &|percent| told.borrow_mut().push(percent)).map(|_clean| ());
    (outcome, told.into_inner())
}

#[test]
fn a_picture_that_shrinks_reports_many_steps_up_to_100() {
    for bytes in [jpeg_rgb(5000, 400), png_rgba(400, 5000)] {
        let (outcome, told) = heard(bytes);
        outcome.expect("cleans");
        assert!(
            told.is_sorted_by(|earlier, later| earlier < later),
            "only up: {told:?}"
        );
        assert!(told.len() > 10, "the shrink is seen: {told:?}");
        assert_eq!(told.last(), Some(&100));
    }
}

#[test]
fn a_small_picture_reports_its_parts() {
    let (outcome, told) = heard(jpeg_rgb(40, 30));
    outcome.expect("cleans");
    assert_eq!(told, [15, 88, 100]);
}

#[test]
fn a_refused_picture_never_reports_100() {
    let (outcome, told) = heard(b"not a picture at all".to_vec());
    outcome.expect_err("refused");
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn every_try_that_is_too_large_comes_closer_to_the_end() {
    let pixels = (0..200 * 150 * 3_u32)
        .map(|i| u8::try_from(i.wrapping_mul(2_654_435_761) >> 24).unwrap_or(0))
        .collect();
    let told = RefCell::new(Vec::new());
    let report = |percent| told.borrow_mut().push(percent);
    let progress = Progress::new(&report);
    progress.at(85);
    let picture = Picture::new(200, 150, Channels::Rgb, pixels);
    let (kept, bytes) = fit_jpeg(picture, None, 20_000, &progress).expect("fits");
    assert!(bytes.len() <= 20_000);
    let mut side = 200;
    let mut tries = 1;
    while side > kept.width() {
        side = side * 3 / 4;
        tries += 1;
    }
    assert!((2..=4).contains(&tries), "{tries} tries were too large");
    let steps = [85, 92, 96, 98, 99];
    assert_eq!(told.into_inner(), steps.get(..=tries).expect("in range"));
}
