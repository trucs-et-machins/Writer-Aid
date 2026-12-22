//! Memory and time, measured by hand on a release build, one process per file. Both tests are
//! ignored: they need `WA_CLEAN_PEAK_OUT` (write a fixture) or `WA_CLEAN_PEAK_IN` (measure).

use super::super::clean::ingest;
use super::build::png_with;
use png::{BitDepth, ColorType as PngColor};
use std::io::Write;
use std::time::Instant;

const WIDTH: u32 = 8192;
const HEIGHT: u32 = 4608;

/// Writes the 8192 by 4608 RGBA gradient fixture to `WA_CLEAN_PEAK_OUT`.
#[test]
#[ignore = "run by hand: WA_CLEAN_PEAK_OUT=path cargo test --release"]
fn write_the_peak_fixture() {
    let Ok(path) = std::env::var("WA_CLEAN_PEAK_OUT") else {
        return;
    };
    let mut data = Vec::with_capacity(
        usize::try_from(WIDTH).unwrap_or(0) * usize::try_from(HEIGHT).unwrap_or(0) * 4,
    );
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

/// Ingests the fixture named by `WA_CLEAN_PEAK_IN` and prints the peak resident size and time.
#[test]
#[ignore = "run by hand: WA_CLEAN_PEAK_IN=path cargo test --release"]
fn measure_the_peak_of_one_ingest() {
    let Ok(path) = std::env::var("WA_CLEAN_PEAK_IN") else {
        return;
    };
    let bytes = std::fs::read(path).expect("fixture readable");
    let started = Instant::now();
    let clean = ingest(bytes).expect("accepted");
    let elapsed = started.elapsed();
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = status
        .lines()
        .find(|line| line.starts_with("VmHWM"))
        .unwrap_or("VmHWM unknown");
    println!(
        "{peak} | {:?} | {} bytes out | {}x{}",
        elapsed,
        clean.bytes.len(),
        clean.width,
        clean.height
    );
}
