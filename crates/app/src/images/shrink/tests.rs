//! The shrink gives the bytes it gave before it used threads, for any number of them.

mod reference;

use std::cell::RefCell;

use super::crew::Crew;
use super::fit_with;
use crate::images::{Channels, Picture, Refusal};

/// A crew of `threads` with a common stack size.
const fn crew(threads: usize) -> Crew {
    Crew {
        threads,
        stack: 256 * 1024,
    }
}

/// A picture of scattered samples, alpha 0 and 255 among them.
fn scattered(width: u32, height: u32, channels: Channels) -> Picture {
    let mut seed = width.wrapping_mul(31).wrapping_add(height);
    let samples = u64::from(width) * u64::from(height) * channels.count();
    let pixels = (0..samples)
        .map(|_sample| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            match seed >> 28 {
                0 | 1 => 0,
                2 | 3 => 255,
                _ => u8::try_from((seed >> 16) & 255).expect("masked"),
            }
        })
        .collect();
    Picture::new(width, height, channels, pixels)
}

#[test]
fn any_number_of_threads_gives_the_bytes_of_the_sequential_shrink() {
    let sizes = [
        (64, 48, 32),
        (48, 64, 32),
        (300, 200, 123),
        (200, 301, 199),
        (257, 129, 256),
        (400, 1, 100),
        (1, 400, 100),
        (400, 7, 100),
        (400, 16, 100),
        (37, 500, 9),
        (90, 90, 1),
        (640, 480, 411),
    ];
    for (width, height, max_side) in sizes {
        for channels in [Channels::Rgb, Channels::Rgba] {
            let picture = scattered(width, height, channels);
            let expected = reference::shrink(&picture, max_side);
            for threads in 1..=5 {
                let shrunk = fit_with(picture.clone(), max_side, crew(threads), &|_, _| {})
                    .expect("shrinks");
                assert!(
                    shrunk == expected,
                    "{width}x{height} {channels:?} to {max_side} with {threads} threads"
                );
            }
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn helpers_that_cannot_start_leave_the_work_to_the_calling_thread() {
    let none = Crew {
        threads: 4,
        stack: 1 << 60,
    };
    let refused = std::thread::Builder::new()
        .stack_size(none.stack)
        .spawn(|| {});
    assert!(refused.is_err(), "such a thread cannot start");
    let picture = scattered(300, 200, Channels::Rgba);
    let expected = reference::shrink(&picture, 100);
    let shrunk = fit_with(picture, 100, none, &|_, _| {}).expect("shrinks all the same");
    assert!(shrunk == expected, "the same bytes");
}

#[test]
fn the_steps_go_up_to_the_total_on_the_calling_thread() {
    let caller = std::thread::current().id();
    for threads in 1..=5 {
        let told = RefCell::new(Vec::new());
        fit_with(
            scattered(300, 200, Channels::Rgb),
            150,
            crew(threads),
            &|done, total| {
                assert_eq!(std::thread::current().id(), caller);
                assert_eq!(total, 300, "200 source rows and 100 written ones");
                told.borrow_mut().push(done);
            },
        )
        .expect("shrinks");
        let told = told.into_inner();
        assert!(told.is_sorted(), "{told:?}");
        assert_eq!(told.last(), Some(&300));
    }
}

#[test]
fn a_row_that_fails_or_panics_in_a_helper_refuses_the_pass() {
    let caller = std::thread::current().id();
    for threads in 1..=5 {
        let failed = crew(threads).fill(
            &mut [0; 90],
            3,
            &|row, _line| {
                if row == 17 {
                    Err(Refusal::TooLargeDecoded)
                } else {
                    Ok(())
                }
            },
            &|_| {},
        );
        assert_eq!(failed, Err(Refusal::TooLargeDecoded), "{threads} threads");
    }
    let started = std::sync::Barrier::new(2);
    let panicked = crew(2).fill(
        &mut [0; 2],
        1,
        &|_row, _line| {
            started.wait();
            assert_eq!(std::thread::current().id(), caller, "a helper panics");
            Ok(())
        },
        &|_| {},
    );
    assert_eq!(panicked, Err(Refusal::Unreadable));
}
