//! Memory and time, measured by hand on a release build, one process per file. The tests are
//! ignored: run them with `--release --ignored` and the environment variable each one names.

use super::super::decode::{Format, decode};
use super::super::output::write;
use super::super::progress::Progress;
use super::super::shrink::fit;
use super::build::png_with;
use png::{BitDepth, ColorType as PngColor};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::io::Write;
use std::time::Instant;

/// Hex SHA-256 of bytes, to compare outputs between builds.
pub(super) fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            write!(hex, "{byte:02x}").expect("a String takes any text");
            hex
        })
}

/// The peak resident size of this process, as Linux reports it.
pub(super) fn peak() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find(|line| line.starts_with("VmHWM"))
        .unwrap_or("VmHWM unknown")
        .to_owned()
}

const WIDTH: u32 = 8192;
const HEIGHT: u32 = 4608;

/// Writes the 8192 by 4608 RGBA gradient fixture to `WA_CLEAN_PEAK_OUT`.
#[test]
#[ignore = "run by hand: WA_CLEAN_PEAK_OUT=path cargo test --release"]
fn write_the_peak_fixture() {
    let Ok(path) = std::env::var("WA_CLEAN_PEAK_OUT") else {
        return;
    };
    let mut data = Vec::new();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let value = u8::try_from((x + y) % 256).unwrap_or(0);
            data.extend([value, value, 255 - value, 255]);
        }
    }
    let png = png_with(WIDTH, HEIGHT, PngColor::Rgba, BitDepth::Eight, &data);
    let mut file = std::fs::File::create(path).expect("fixture file");
    file.write_all(&png).expect("fixture written");
}

/// Times each part of one cleaning of the fixture named by `WA_CLEAN_PEAK_IN`, then prints the
/// peak resident size.
#[test]
#[ignore = "run by hand: WA_CLEAN_PEAK_IN=path cargo test --release"]
fn measure_the_peak_and_the_parts_of_one_ingest() {
    let Ok(path) = std::env::var("WA_CLEAN_PEAK_IN") else {
        return;
    };
    let bytes = std::fs::read(path).expect("fixture readable");
    let decode_clock = Instant::now();
    let picture = decode(&bytes).expect("decodes");
    let decode_time = decode_clock.elapsed();
    let shrink_clock = Instant::now();
    let shrunk = fit(picture, &|_, _| {}).expect("shrinks");
    let shrink_time = shrink_clock.elapsed();
    let write_clock = Instant::now();
    let written = write(shrunk, None, Format::Png, &Progress::new(&|_| {})).expect("writes");
    let (format, out) = (written.format, written.bytes);
    let write_time = write_clock.elapsed();
    println!("{}", peak());
    println!(
        "decode {decode_time:?} | shrink {shrink_time:?} | encode {write_time:?} | {format:?} {} bytes | sha {}",
        out.len(),
        digest(&out)
    );
}

/// A photograph-like RGBA picture: a gradient with a little noise, opaque.
pub(super) fn photo_like(width: u32, height: u32) -> Vec<u8> {
    let mut seed = 1_u32;
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let jitter = i32::try_from(seed >> 29).unwrap_or(0) - 4;
            let r = i32::try_from(x * 255 / (width - 1)).unwrap_or(0) + jitter;
            let g = i32::try_from(y * 255 / (height - 1)).unwrap_or(0) + jitter;
            let b = i32::try_from((x + y) * 255 / (width + height - 2)).unwrap_or(0) + jitter;
            data.extend([clamp(r), clamp(g), clamp(b), 255]);
        }
    }
    data
}

/// A map-like RGBA picture: flat regions of five colours and thin dark grid lines, opaque.
fn map_like(width: u32, height: u32) -> Vec<u8> {
    let palette = [
        [230, 220, 180],
        [150, 200, 140],
        [120, 160, 220],
        [200, 170, 120],
        [240, 240, 240],
    ];
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let region = usize::try_from((x / 512 + y / 512) % 5).unwrap_or(0);
            let grid = x % 64 == 0 || y % 64 == 0;
            let colour = if grid {
                [60, 40, 30]
            } else {
                palette.get(region).copied().unwrap_or([0; 3])
            };
            data.extend(colour);
            data.push(255);
        }
    }
    data
}

fn clamp(value: i32) -> u8 {
    u8::try_from(value.clamp(0, 255)).unwrap_or(0)
}

/// Shrinks a photograph-like and a map-like 8192 by 4608 picture, then encodes each at every
/// PNG compression level, printing time and size.
#[test]
#[ignore = "run by hand: cargo test --release -- --ignored compare_png_compression"]
fn compare_png_compression() {
    use png::{Compression, Encoder, Info};
    for (name, data) in [
        ("photo", photo_like(WIDTH, HEIGHT)),
        ("map", map_like(WIDTH, HEIGHT)),
    ] {
        let picture = super::super::Picture::new(WIDTH, HEIGHT, super::super::Channels::Rgba, data);
        let shrink_clock = Instant::now();
        let shrunk = fit(picture, &|_, _| {}).expect("shrinks");
        println!(
            "{name}: shrink {:?} | pixels sha {}",
            shrink_clock.elapsed(),
            digest(shrunk.pixels())
        );
        let (width, height) = (shrunk.width(), shrunk.height());
        for level in [
            Compression::Fastest,
            Compression::Fast,
            Compression::Balanced,
            Compression::High,
        ] {
            let mut info = Info::with_size(width, height);
            info.color_type = PngColor::Rgba;
            info.bit_depth = BitDepth::Eight;
            let mut out = Vec::new();
            let level_clock = Instant::now();
            let mut encoder = Encoder::with_info(&mut out, info).expect("info");
            encoder.set_compression(level);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(shrunk.pixels()).expect("data");
            writer.finish().expect("finish");
            println!(
                "{name} {level:?}: encode {:?}, {} bytes",
                level_clock.elapsed(),
                out.len()
            );
        }
    }
}
