use super::decode::decode;
use super::{Channels, CleanImage, MAX_INPUT_BYTES, Refusal};
use zeroize::Zeroizing;

mod bombs;
mod build;
mod clean_build;
mod clean_grid;
mod clean_meta;
mod clean_orient;
mod clean_output;
mod clean_peak;
mod clean_photo;
mod clean_profile;
mod clean_progress;
mod clean_resize;
mod deflate;
mod fixtures_jpeg;
mod fixtures_jpeg_ni;
mod fixtures_png_webp;
mod jpeg_cases;
mod png_cases;
mod png_samples;
mod webp_cases;
use build::*;
use fixtures_png_webp::INTERLACED_RGBA;

/// Cleans a picture whose progress nobody hears.
fn ingest(bytes: impl Into<Zeroizing<Vec<u8>>>) -> Result<CleanImage, Refusal> {
    super::ingest(bytes, &|_percent| {})
}

#[test]
fn accepts_small_png_jpeg_and_webp() {
    let png = decode(&png_rgba(16, 8)).expect("PNG accepted");
    assert_eq!(png.channels(), Channels::Rgba);
    assert_eq!((png.width(), png.height()), (16, 8));
    let jpeg = decode(&jpeg_rgb(16, 8)).expect("JPEG accepted");
    assert_eq!(jpeg.channels(), Channels::Rgb);
    assert_eq!((jpeg.width(), jpeg.height()), (16, 8));
    let webp = decode(&webp_lossless(16, 8)).expect("WebP accepted");
    assert_eq!(webp.channels(), Channels::Rgba);
}

#[test]
fn accepts_8192_by_4608_rgba_at_the_limit() {
    let image = decode(&png_rgba(8192, 4608)).expect("144 MiB decoded is within 160 MiB");
    assert_eq!((image.width(), image.height()), (8192, 4608));
}

#[test]
fn refuses_declared_size_over_160_mib_without_decoding() {
    assert_eq!(
        decode(&png_header(6600, 6600)),
        Err(Refusal::TooLargeDecoded)
    );
    assert_eq!(
        decode(&png_header(60_000, 60_000)),
        Err(Refusal::TooLargeDecoded)
    );
}

#[test]
fn refuses_input_over_25_mib_before_decoding() {
    let big = vec![0_u8; MAX_INPUT_BYTES + 1];
    assert_eq!(decode(&big), Err(Refusal::TooBig));
    let at_limit = vec![0_u8; MAX_INPUT_BYTES];
    assert_ne!(decode(&at_limit), Err(Refusal::TooBig));
}

#[test]
fn sixteen_bit_png_becomes_eight_bit() {
    let picture = decode(&png_rgba16(4, 4)).expect("accepted");
    assert_eq!(picture.channels(), Channels::Rgba);
    assert_eq!(
        picture.pixels().get(..4),
        Some(&[0x12, 0x56, 0x9A, 0xFF][..])
    );
}

#[test]
fn refuses_animated_png_and_webp() {
    assert_eq!(decode(&apng(16, 16)), Err(Refusal::Animated));
    assert_eq!(decode(&animated_webp(4, 4)), Err(Refusal::Animated));
}

#[test]
fn refuses_cmyk_jpeg_from_its_frame_header() {
    decode(&jpeg_rgb(16, 16)).expect("colour JPEG accepted");
    assert_eq!(decode(&four_component_jpeg(16, 16)), Err(Refusal::Cmyk));
}

#[test]
fn refuses_markup_and_other_formats_by_their_bytes() {
    assert_eq!(
        decode(b"  \n<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
        Err(Refusal::Svg)
    );
    assert_eq!(
        decode(b"\xEF\xBB\xBF<?xml version=\"1.0\"?><svg/>"),
        Err(Refusal::Svg)
    );
    assert_eq!(
        decode(b"GIF89a\0\0\0\0\0\0\0\0\0\0\0\0\0"),
        Err(Refusal::NotAPicture)
    );
    assert_eq!(
        decode(b"plain text, not a picture"),
        Err(Refusal::NotAPicture)
    );
    assert_eq!(decode(&[]), Err(Refusal::NotAPicture));
}

#[test]
fn accepts_a_png_whatever_name_it_was_saved_under() {
    decode(&png_rgba(3, 3)).expect("PNG accepted");
}

#[test]
fn truncated_and_corrupted_files_are_errors_never_panics() {
    for bytes in [png_rgba(64, 32), jpeg_rgb(64, 32), webp_lossless(64, 32)] {
        for cut in (0..bytes.len()).step_by(7) {
            drop(decode(&bytes[..cut]));
        }
        for at in (0..bytes.len()).step_by(5) {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0xA5;
            drop(decode(&damaged));
        }
    }
    assert_eq!(decode(&png_rgba(64, 32)[..40]), Err(Refusal::Unreadable));
}

#[test]
fn reasons_name_no_file() {
    let all = [
        Refusal::TooBig,
        Refusal::NotAPicture,
        Refusal::Svg,
        Refusal::Animated,
        Refusal::Cmyk,
        Refusal::UnsupportedJpeg,
        Refusal::TooManyScans,
        Refusal::TooLargeDecoded,
        Refusal::TooLargeProgressive,
        Refusal::Unreadable,
    ];
    for refusal in all {
        let text = refusal.to_string();
        assert_ne!(text, "");
        assert!(!text.contains(['/', '\\', '.']), "{text}");
    }
}

#[test]
fn interlaced_png_decodes_to_its_source_pattern() {
    let picture = decode(INTERLACED_RGBA).expect("interlaced accepted");
    assert_eq!(picture.channels(), Channels::Rgba);
    assert_eq!((picture.width(), picture.height()), (16, 16));
    for (index, pixel) in picture.pixels().chunks(4).enumerate() {
        let (x, y) = (index % 16, index / 16);
        let alpha = if (x + y).is_multiple_of(3) { 128 } else { 255 };
        let want = [
            u8::try_from(17 * x).expect("pattern"),
            u8::try_from(17 * y).expect("pattern"),
            u8::try_from(8 * (x + y)).expect("pattern"),
            alpha,
        ];
        assert_eq!(pixel, want, "pixel {x},{y}");
    }
}
