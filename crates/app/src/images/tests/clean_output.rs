//! Output rules: the format each source gets, the alpha rule and the 8 MiB rules.

use super::super::decode::decode;
use super::super::output::{OutputFormat, choose_jpeg};
use super::super::progress::Progress;
use super::super::{Channels, Refusal};
use super::build::{png_with, webp_lossless};
use super::clean_build::{Extras, jpeg_with_extras};
use super::ingest;
use jpeg_encoder::{ColorType as JpegColor, Encoder as JpegEncoder, SamplingFactor};
use png::{BitDepth, ColorType as PngColor};
use zeroize::Zeroizing;

const EIGHT_MIB: usize = 8 * 1024 * 1024;

/// Bytes of pseudo-random noise (a fixed generator, so the test is repeatable).
fn noise(length: usize, seed: u32) -> Vec<u8> {
    let mut state = seed;
    (0..length)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            u8::try_from(state >> 24).unwrap_or(0)
        })
        .collect()
}

/// The sampling bytes (one per component) of the first frame of a JPEG.
fn sampling(jpeg: &[u8]) -> Vec<u8> {
    let at = jpeg
        .windows(2)
        .position(|window| window == [0xFF, 0xC0])
        .unwrap_or(0);
    let count = usize::from(jpeg.get(at + 9).copied().unwrap_or(0));
    (0..count)
        .filter_map(|index| jpeg.get(at + 11 + index * 3).copied())
        .collect()
}

/// A JPEG at `quality` with 4:4:4 sampling, straight from the encoder (no metadata).
fn direct_444(width: u16, height: u16, data: &[u8], quality: u8) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new(&mut out, quality);
    encoder.set_sampling_factor(SamplingFactor::R_4_4_4);
    encoder
        .encode(data, width, height, JpegColor::Rgb)
        .expect("encodes");
    out
}

#[test]
fn a_jpeg_source_gives_a_444_jpeg() {
    let input = jpeg_with_extras(
        32,
        32,
        JpegColor::Rgb,
        &[90; 32 * 32 * 3],
        &Extras::default(),
    );
    let clean = ingest(input).expect("accepted");
    assert_eq!(clean.format, OutputFormat::Jpeg);
    assert_eq!(sampling(&clean.bytes), vec![0x11, 0x11, 0x11]);
}

#[test]
fn a_png_with_varied_alpha_round_trips_exactly() {
    let data: Vec<u8> = (0..16 * 16_u32)
        .flat_map(|i| {
            let i = u8::try_from(i % 256).unwrap_or(0);
            [i.wrapping_mul(7), i.wrapping_mul(3), i, i.wrapping_mul(5)]
        })
        .collect();
    let input = png_with(16, 16, PngColor::Rgba, BitDepth::Eight, &data);
    let clean = ingest(input).expect("accepted");
    assert_eq!(clean.format, OutputFormat::Png);
    let picture = decode(&clean.bytes).expect("reads back");
    assert_eq!(picture.channels(), Channels::Rgba);
    assert_eq!(picture.pixels(), data.as_slice());
}

#[test]
fn an_opaque_alpha_channel_is_dropped() {
    let data = [40, 50, 60, 255].repeat(16 * 16);
    let clean = ingest(png_with(16, 16, PngColor::Rgba, BitDepth::Eight, &data)).expect("accepted");
    assert_eq!(clean.format, OutputFormat::Png);
    assert_eq!(
        decode(&clean.bytes).expect("reads").channels(),
        Channels::Rgb
    );
}

#[test]
fn a_lossless_webp_source_gives_a_png() {
    let clean = ingest(webp_lossless(16, 16)).expect("accepted");
    assert_eq!(clean.format, OutputFormat::Png);
    let picture = decode(&clean.bytes).expect("reads");
    assert_eq!(picture.pixels().get(..3), Some([10, 20, 30].as_slice()));
}

#[test]
fn an_opaque_png_over_8_mib_becomes_a_jpeg_at_quality_90_or_the_fallbacks() {
    let data = noise(1800 * 1800 * 3, 7);
    let input = png_with(1800, 1800, PngColor::Rgb, BitDepth::Eight, &data);
    assert!(input.len() > EIGHT_MIB, "the PNG is over 8 MiB");
    let clean = ingest(input).expect("photographs are never refused for size");
    assert_eq!(clean.format, OutputFormat::Jpeg);
    let picture_direct = |quality| direct_444(1800, 1800, &data, quality);
    let expected = [90_u8, 80, 70, 60]
        .into_iter()
        .map(picture_direct)
        .find(|bytes| bytes.len() <= EIGHT_MIB)
        .unwrap_or_else(|| picture_direct(60));
    assert!(
        clean.bytes.as_slice() == expected.as_slice(),
        "the rule's quality is written"
    );
}

#[test]
fn a_transparent_png_over_8_mib_is_refused() {
    let mut data = noise(1500 * 1500 * 4, 9);
    for alpha in data.iter_mut().skip(3).step_by(4) {
        *alpha %= 254;
    }
    let input = png_with(1500, 1500, PngColor::Rgba, BitDepth::Eight, &data);
    assert!(input.len() > EIGHT_MIB);
    assert_eq!(ingest(input).err(), Some(Refusal::TransparentTooLarge));
}

#[test]
fn the_jpeg_rule_steps_down_and_keeps_the_last_quality() {
    let sizes = |quality: u8| -> usize {
        match quality {
            90 => 9_000_000,
            80 => 8_500_000,
            _ => 7_000_000,
        }
    };
    let mut asked = Vec::new();
    let picked = choose_jpeg(|quality| {
        asked.push(quality);
        Ok(Zeroizing::new(vec![0; sizes(quality)]))
    })
    .expect("chosen");
    assert_eq!(asked, vec![90, 80, 70]);
    assert_eq!(picked.len(), 7_000_000);
    let mut retried = Vec::new();
    let kept = choose_jpeg(|quality| {
        retried.push(quality);
        Ok(Zeroizing::new(vec![0; 9_000_000]))
    })
    .expect("never refused for size");
    assert_eq!(retried, vec![90, 80, 70, 60]);
    assert_eq!(kept.len(), 9_000_000);
}

#[test]
fn a_fitting_jpeg_is_not_retried() {
    let mut asked = Vec::new();
    choose_jpeg(|quality| {
        asked.push(quality);
        Ok(Zeroizing::new(vec![0; 1000]))
    })
    .expect("chosen");
    assert_eq!(asked, vec![90]);
}

#[test]
fn a_jpeg_over_a_small_limit_shrinks_until_it_fits_and_reports_the_new_size() {
    use super::super::output::fit_jpeg;
    use super::super::{Picture, decode::decode};
    const LIMIT: usize = 30_000;
    let data = noise(300 * 300 * 3, 11);
    let picture = Picture::new(300, 300, Channels::Rgb, data);
    let (shrunk, bytes) =
        fit_jpeg(picture, None, LIMIT, &Progress::new(&|_| {})).expect("never refused");
    assert!(bytes.len() <= LIMIT, "{} bytes", bytes.len());
    assert!(shrunk.width() < 300, "the longest side went down");
    let read = decode(&bytes).expect("the JPEG reads back");
    assert_eq!(
        (read.width(), read.height()),
        (shrunk.width(), shrunk.height())
    );
    assert_eq!(shrunk.width(), shrunk.height(), "a square stays square");
}

#[test]
fn a_noisy_jpeg_over_the_real_limit_is_written_within_it_at_a_smaller_size() {
    use super::build::jpeg_with;
    use jpeg_encoder::ColorType as JpegColor;
    let data = noise(3200 * 3200 * 3, 13);
    let input = jpeg_with(3200, 3200, JpegColor::Rgb, &data, false);
    let clean = ingest(input).expect("photographs are never refused for size");
    assert_eq!(clean.format, OutputFormat::Jpeg);
    assert!(
        clean.bytes.len() <= EIGHT_MIB,
        "{} bytes",
        clean.bytes.len()
    );
    assert!(
        clean.width < 3200 && clean.height < 3200,
        "{}x{}",
        clean.width,
        clean.height
    );
    let read = decode(&clean.bytes).expect("reads back");
    assert_eq!((read.width(), read.height()), (clean.width, clean.height));
}
