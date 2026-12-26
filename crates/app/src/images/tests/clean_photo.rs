//! A 48-megapixel phone photo, measured by hand on a release build: time and peak memory of one
//! whole cleaning. The tests are ignored: run each with `--release --ignored` and the
//! environment variable it names, one process per run.

use std::io::Write as _;
use std::time::Instant;

use super::super::Channels;
use super::super::decode::decode;
use super::super::shrink::fit;
use super::build::jpeg_with;
use super::clean_peak::{digest, peak, photo_like};
use super::ingest;

/// Writes a synthetic 8064 by 6048 photograph-like JPEG to `WA_CLEAN_PHOTO_OUT`.
#[test]
#[ignore = "run by hand: WA_CLEAN_PHOTO_OUT=path cargo test --release"]
fn write_the_photo_fixture() {
    let Ok(path) = std::env::var("WA_CLEAN_PHOTO_OUT") else {
        return;
    };
    let (width, height) = (8064, 6048);
    let rgb: Vec<u8> = photo_like(width, height)
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|&[red, green, blue, _]| [red, green, blue])
        .collect();
    let jpeg = jpeg_with(width, height, jpeg_encoder::ColorType::Rgb, &rgb, false);
    println!("{} bytes", jpeg.len());
    let mut file = std::fs::File::create(path).expect("fixture file");
    file.write_all(&jpeg).expect("fixture written");
}

/// Times one whole cleaning of the picture named by `WA_CLEAN_PHOTO_IN`, then prints the peak
/// resident size and the digest of the output.
#[test]
#[ignore = "run by hand: WA_CLEAN_PHOTO_IN=path cargo test --release"]
fn measure_one_whole_ingest() {
    let Ok(path) = std::env::var("WA_CLEAN_PHOTO_IN") else {
        return;
    };
    let bytes = std::fs::read(path).expect("fixture readable");
    let clock = Instant::now();
    let clean = ingest(bytes).expect("cleans");
    let time = clock.elapsed();
    println!(
        "ingest {time:?} | {} | {:?} {}x{} {} bytes | sha {}",
        peak(),
        clean.format,
        clean.width,
        clean.height,
        clean.bytes.len(),
        digest(&clean.bytes)
    );
}

/// Times the decode and the shrink of the picture named by `WA_CLEAN_PHOTO_IN` on their own.
#[test]
#[ignore = "run by hand: WA_CLEAN_PHOTO_IN=path cargo test --release"]
fn measure_the_decode_and_the_shrink() {
    let Ok(path) = std::env::var("WA_CLEAN_PHOTO_IN") else {
        return;
    };
    let bytes = std::fs::read(path).expect("fixture readable");
    let decode_clock = Instant::now();
    let picture = decode(&bytes).expect("decodes");
    let decode_time = decode_clock.elapsed();
    assert_eq!(picture.channels(), Channels::Rgb);
    let shrink_clock = Instant::now();
    let shrunk = fit(picture, &|_, _| {}).expect("shrinks");
    println!(
        "decode {decode_time:?} | shrink {:?} | {}x{}",
        shrink_clock.elapsed(),
        shrunk.width(),
        shrunk.height()
    );
}
