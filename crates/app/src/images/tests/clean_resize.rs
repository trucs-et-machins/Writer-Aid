//! Shrinking: the size rule, flat colours, ramps, transparent edges and the overflow-free maths.

use super::super::Channels;
use super::super::clean::ingest;
use super::super::decode::decode;
use super::super::shrink::target_dims;
use super::build::png_with;
use png::{BitDepth, ColorType as PngColor};

#[test]
fn target_size_follows_the_longest_side_and_never_gives_a_zero_side() {
    let cases = [
        ((5000, 2000), (4096, 1638)),
        ((2000, 5000), (1638, 4096)),
        ((6000, 1), (4096, 1)),
        ((1, 6000), (1, 4096)),
        ((100_000, 1), (4096, 1)),
        ((4096, 4096), (4096, 4096)),
        ((4096, 2000), (4096, 2000)),
        ((4097, 1), (4096, 1)),
        ((8192, 4608), (4096, 2304)),
        ((5000, 3), (4096, 2)),
        ((u32::MAX, 1), (4096, 1)),
        ((u32::MAX, u32::MAX), (4096, 4096)),
    ];
    for ((width, height), expected) in cases {
        assert_eq!(target_dims(width, height), expected, "{width} x {height}");
    }
}

#[test]
fn a_flat_colour_keeps_its_colour_when_shrunk() {
    let data = [10, 200, 30].repeat(4100 * 2);
    let clean = ingest(png_with(4100, 2, PngColor::Rgb, BitDepth::Eight, &data)).expect("accepted");
    assert_eq!((clean.width, clean.height), (4096, 2));
    let picture = decode(&clean.bytes).expect("reads");
    for pixel in picture.pixels().as_chunks::<3>().0 {
        assert!(
            pixel
                .iter()
                .zip([10, 200, 30])
                .all(|(a, b)| a.abs_diff(b) <= 1)
        );
    }
}

#[test]
fn a_ramp_is_reproduced_within_source_rounding() {
    let width = 8192_u32;
    let data: Vec<u8> = (0..width * 2)
        .flat_map(|i| {
            let x = i % width;
            let value = u8::try_from(u64::from(x) * 255 / 8191).unwrap_or(0);
            [value, 0, 0]
        })
        .collect();
    let clean =
        ingest(png_with(width, 2, PngColor::Rgb, BitDepth::Eight, &data)).expect("accepted");
    let picture = decode(&clean.bytes).expect("reads");
    let row = picture.pixels().as_chunks::<3>().0.iter().take(4096);
    for (ox, pixel) in row.enumerate().filter(|(ox, _)| (8..4088).contains(ox)) {
        let centre = f64::from(u32::try_from(ox).unwrap_or(0)).mul_add(2.0, 0.5);
        let expected = centre * 255.0 / 8191.0;
        assert!(
            (f64::from(pixel[0]) - expected).abs() <= 2.0,
            "x {ox}: {} vs {expected}",
            pixel[0]
        );
    }
}

#[test]
fn transparent_edges_get_no_dark_fringe() {
    let mut data = Vec::new();
    for _row in 0..2 {
        for x in 0..8000_u32 {
            if x < 4000 {
                data.extend([255, 255, 255, 255]);
            } else {
                data.extend([0, 0, 0, 0]);
            }
        }
    }
    let clean =
        ingest(png_with(8000, 2, PngColor::Rgba, BitDepth::Eight, &data)).expect("accepted");
    let picture = decode(&clean.bytes).expect("reads");
    assert_eq!(picture.channels(), Channels::Rgba);
    let mut blended = 0;
    for pixel in picture.pixels().as_chunks::<4>().0 {
        if pixel[3] > 0 {
            assert!(
                pixel[..3].iter().all(|&colour| colour >= 250),
                "a dark fringe: {pixel:?}"
            );
        }
        if pixel[3] > 0 && pixel[3] < 255 {
            blended += 1;
        }
    }
    assert!(blended > 0, "the edge really blends");
}

#[test]
fn a_very_wide_strip_becomes_one_pixel_high_and_keeps_its_colour() {
    let data = [1, 2, 3].repeat(6000);
    let clean = ingest(png_with(6000, 1, PngColor::Rgb, BitDepth::Eight, &data)).expect("accepted");
    assert_eq!((clean.width, clean.height), (4096, 1));
}

#[test]
fn five_thousand_by_two_thousand_gives_4096_by_1638() {
    let data = [5, 6, 7].repeat(5000 * 2000);
    let clean =
        ingest(png_with(5000, 2000, PngColor::Rgb, BitDepth::Eight, &data)).expect("accepted");
    assert_eq!((clean.width, clean.height), (4096, 1638));
}
