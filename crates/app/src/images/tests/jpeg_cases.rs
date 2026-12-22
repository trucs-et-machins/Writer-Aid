//! JPEG cases: sequential, progressive, restart and grey fixtures checked against the source
//! pattern, and the markers the gate refuses (12-bit, arithmetic, lossless, scans, sizes).

use super::super::decode::decode;
use super::super::jpeg::walk::{Frame, inspect};
use super::super::jpeg::{agrees, decode_framed};
use super::super::{Channels, Picture, Refusal};
use super::build::{jpeg_rgb, jpeg_with};
use super::fixtures_jpeg::{GREY, PROGRESSIVE_GREY, PROGRESSIVE_RGB, RESTART_RGB, SEQUENTIAL_RGB};
use super::fixtures_jpeg_ni::{NON_INTERLEAVED_RESTART_RGB, NON_INTERLEAVED_RGB};
use jpeg_encoder::ColorType;

/// Largest difference from the source allowed for a quality-100 JPEG of the pattern.
const TOLERANCE: u8 = 6;

/// The RGB pattern the colour fixtures were made from: 17 x, 17 y, 8 (x + y).
fn colour_pattern() -> Vec<u8> {
    (0..16_u32)
        .flat_map(|y| (0..16_u32).flat_map(move |x| [17 * x, 17 * y, 8 * (x + y)]))
        .map(|value| u8::try_from(value).expect("pattern byte"))
        .collect()
}

/// The grey pattern the grey fixtures were made from: 8 (x + y).
fn grey_pattern() -> Vec<u8> {
    (0..16_u32)
        .flat_map(|y| (0..16_u32).map(move |x| 8 * (x + y)))
        .map(|value| u8::try_from(value).expect("pattern byte"))
        .collect()
}

/// Asserts a 16 by 16 picture is within `TOLERANCE` of the expected samples on every channel.
fn assert_near(picture: &Picture, expected: &[u8], channels: Channels) {
    assert_eq!((picture.width(), picture.height()), (16, 16));
    assert_eq!(picture.channels(), channels);
    let worst = picture
        .pixels()
        .iter()
        .zip(expected)
        .map(|(got, want)| got.abs_diff(*want))
        .max()
        .unwrap_or(0);
    assert!(worst <= TOLERANCE, "largest difference {worst}");
}

#[test]
fn sequential_rgb_matches_its_source_pattern() {
    let picture = decode(SEQUENTIAL_RGB).expect("accepted");
    assert_near(&picture, &colour_pattern(), Channels::Rgb);
}

#[test]
fn progressive_rgb_with_non_interleaved_scans_matches_its_source_pattern() {
    let picture = decode(PROGRESSIVE_RGB).expect("accepted");
    assert_near(&picture, &colour_pattern(), Channels::Rgb);
}

#[test]
fn restart_markers_are_followed() {
    let picture = decode(RESTART_RGB).expect("accepted");
    assert_near(&picture, &colour_pattern(), Channels::Rgb);
}

#[test]
fn grey_jpegs_come_out_as_equal_rgb_channels() {
    let grey = grey_pattern();
    let expanded: Vec<u8> = grey
        .iter()
        .flat_map(|&value| [value, value, value])
        .collect();
    assert_near(&decode(GREY).expect("accepted"), &expanded, Channels::Rgb);
    assert_near(
        &decode(PROGRESSIVE_GREY).expect("accepted"),
        &expanded,
        Channels::Rgb,
    );
}

#[test]
fn every_truncation_is_an_error() {
    for bytes in [SEQUENTIAL_RGB, PROGRESSIVE_RGB, RESTART_RGB] {
        for cut in 0..bytes.len() {
            assert!(decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
    }
}

/// A frame header segment (SOF) for `count` components of 16 by 16 at `precision` bits.
fn frame(marker: u8, precision: u8, count: u8, width: u16, height: u16) -> Vec<u8> {
    let mut out = vec![0xFF, marker];
    let length = 8 + 3 * u16::from(count);
    out.extend(length.to_be_bytes());
    out.push(precision);
    out.extend(height.to_be_bytes());
    out.extend(width.to_be_bytes());
    out.push(count);
    for id in 1..=count {
        out.extend([id, 0x11, 0]);
    }
    out
}

/// A start-of-image, `frame`, then the given bytes and the end-of-image marker.
fn stream(frame: &[u8], body: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    out.extend(frame);
    out.extend(body);
    out.extend([0xFF, 0xD9]);
    out
}

/// A start-of-scan segment for one component, followed by one byte of entropy-coded data.
fn scan() -> Vec<u8> {
    vec![
        0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x00,
    ]
}

#[test]
fn twelve_bit_arithmetic_lossless_and_hierarchical_are_refused() {
    let twelve = stream(&frame(0xC0, 12, 3, 16, 16), &[]);
    assert_eq!(decode(&twelve), Err(Refusal::UnsupportedJpeg));
    let arithmetic = stream(&frame(0xC9, 8, 3, 16, 16), &[]);
    assert_eq!(decode(&arithmetic), Err(Refusal::UnsupportedJpeg));
    let lossless = stream(&frame(0xC3, 8, 3, 16, 16), &[]);
    assert_eq!(decode(&lossless), Err(Refusal::UnsupportedJpeg));
    let two_components = stream(&frame(0xC0, 8, 2, 16, 16), &[]);
    assert_eq!(decode(&two_components), Err(Refusal::UnsupportedJpeg));
}

#[test]
fn more_than_100_scans_are_refused_before_decoding() {
    let body: Vec<u8> = scan().repeat(101);
    let bytes = stream(&frame(0xC2, 8, 1, 16, 16), &body);
    assert_eq!(decode(&bytes), Err(Refusal::TooManyScans));
}

#[test]
fn a_giant_declared_size_is_refused_from_the_header() {
    let bytes = stream(&frame(0xC0, 8, 3, u16::MAX, u16::MAX), &[]);
    assert_eq!(decode(&bytes), Err(Refusal::TooLargeDecoded));
}

#[test]
fn progressive_working_set_over_400_mib_is_refused() {
    let bytes = stream(&frame(0xC2, 8, 3, 7000, 7000), &[]);
    assert_eq!(decode(&bytes), Err(Refusal::TooLargeProgressive));
    let baseline = stream(&frame(0xC0, 8, 3, 7000, 7000), &[]);
    assert_ne!(decode(&baseline), Err(Refusal::TooLargeProgressive));
}

#[test]
fn encoder_output_for_grey_and_progressive_is_accepted() {
    let grey = jpeg_with(16, 16, ColorType::Luma, &grey_pattern(), true);
    decode(&grey).expect("grey accepted");
    decode(&jpeg_rgb(16, 16)).expect("colour accepted");
}

#[test]
fn non_interleaved_scans_match_the_source_pattern() {
    for bytes in [NON_INTERLEAVED_RGB, NON_INTERLEAVED_RESTART_RGB] {
        let picture = decode(bytes).expect("accepted");
        assert_near(&picture, &colour_pattern(), Channels::Rgb);
    }
}

#[test]
fn a_second_frame_after_a_small_one_is_refused() {
    let body = frame(0xC0, 8, 1, 7000, 7000);
    let bytes = stream(&frame(0xC0, 8, 1, 16, 16), &body);
    assert_eq!(inspect(&bytes), Err(Refusal::UnsupportedJpeg));
}

#[test]
fn zero_width_or_height_is_unreadable() {
    assert_eq!(
        inspect(&stream(&frame(0xC0, 8, 3, 16, 0), &[])),
        Err(Refusal::Unreadable)
    );
    assert_eq!(
        inspect(&stream(&frame(0xC0, 8, 3, 0, 16), &[])),
        Err(Refusal::Unreadable)
    );
}

#[test]
fn the_decoder_size_must_match_the_walked_size() {
    let frame = Frame {
        width: 16,
        height: 16,
        components: 3,
    };
    assert!(agrees(frame, 16, 16));
    assert!(!agrees(frame, 16, 17));
    assert!(!agrees(frame, 17, 16));
}

#[test]
fn a_walked_size_that_differs_from_the_decoders_is_refused() {
    let wrong = Frame {
        width: 16,
        height: 17,
        components: 3,
    };
    assert_eq!(
        decode_framed(SEQUENTIAL_RGB, wrong).map(|_| ()),
        Err(Refusal::Unreadable)
    );
    let right = Frame {
        width: 16,
        height: 16,
        components: 3,
    };
    decode_framed(SEQUENTIAL_RGB, right).expect("matching size decodes");
}
