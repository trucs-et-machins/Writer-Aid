//! WebP cases: lossy, lossless and alpha, checked against the source pattern.

use super::super::Channels;
use super::super::decode::decode;
use super::fixtures_png_webp::{LOSSY_RGB, LOSSY_RGBA};

/// Largest colour difference from the source allowed for a quality-90 lossy WebP. Lossy coding
/// misses by up to 17 at the saturated right edge of the 16-pixel fixture.
const LOSSY_TOLERANCE: u8 = 24;

/// The RGB pattern of the fixtures: 17 x, 17 y, 8 (x + y).
fn colour(x: u32, y: u32) -> [u8; 3] {
    [17 * x, 17 * y, 8 * (x + y)].map(|value| u8::try_from(value).expect("pattern byte"))
}

/// Alpha of the alpha pattern: 128 where x + y is a multiple of 3, else 255.
fn alpha(x: u32, y: u32) -> u8 {
    if (x + y).is_multiple_of(3) { 128 } else { 255 }
}

#[test]
fn lossy_rgb_stays_near_its_source_pattern() {
    let picture = decode(LOSSY_RGB).expect("accepted");
    assert_eq!(picture.channels(), Channels::Rgb);
    assert_eq!((picture.width(), picture.height()), (16, 16));
    for (index, pixel) in picture.pixels().chunks(3).enumerate() {
        let (x, y) = (
            u32::try_from(index % 16).expect("x"),
            u32::try_from(index / 16).expect("y"),
        );
        for (got, want) in pixel.iter().zip(colour(x, y)) {
            assert!(
                got.abs_diff(want) <= LOSSY_TOLERANCE,
                "pixel {x},{y}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn lossy_with_alpha_keeps_the_alpha_exactly_and_the_colour_nearly() {
    let picture = decode(LOSSY_RGBA).expect("accepted");
    assert_eq!(picture.channels(), Channels::Rgba);
    for (index, pixel) in picture.pixels().chunks(4).enumerate() {
        let (x, y) = (
            u32::try_from(index % 16).expect("x"),
            u32::try_from(index / 16).expect("y"),
        );
        assert_eq!(pixel[3], alpha(x, y), "alpha at {x},{y}");
        for (got, want) in pixel[..3].iter().zip(colour(x, y)) {
            assert!(
                got.abs_diff(want) <= LOSSY_TOLERANCE,
                "pixel {x},{y}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn lossless_with_alpha_decodes_exactly() {
    let mut data = Vec::new();
    for y in 0..16_u32 {
        for x in 0..16_u32 {
            data.extend(colour(x, y));
            data.push(alpha(x, y));
        }
    }
    let mut bytes = Vec::new();
    image_webp::WebPEncoder::new(&mut bytes)
        .encode(&data, 16, 16, image_webp::ColorType::Rgba8)
        .expect("encodes");
    let picture = decode(&bytes).expect("accepted");
    assert_eq!(picture.channels(), Channels::Rgba);
    assert_eq!(picture.pixels(), data.as_slice());
}
