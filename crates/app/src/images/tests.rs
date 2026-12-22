use image::DynamicImage;

use super::decode::decode;
use super::jpeg;
use super::{MAX_INPUT_BYTES, Refusal};

mod bombs;
mod build;
use build::*;

#[test]
fn accepts_small_png_jpeg_and_webp() {
    let png = decode(&png_rgba(16, 8)).expect("PNG accepted");
    assert!(matches!(png, DynamicImage::ImageRgba8(_)));
    assert_eq!((png.width(), png.height()), (16, 8));
    let jpeg = decode(&jpeg_rgb(16, 8)).expect("JPEG accepted");
    assert!(matches!(jpeg, DynamicImage::ImageRgb8(_)));
    assert_eq!((jpeg.width(), jpeg.height()), (16, 8));
    decode(&webp_lossless(16, 8)).expect("WebP accepted");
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
    let DynamicImage::ImageRgba8(rgba) = decode(&png_rgba16(4, 4)).expect("accepted") else {
        panic!("expected 8-bit RGBA");
    };
    assert_eq!(rgba.get_pixel(0, 0).0, [0x12, 0x56, 0x9A, 0xFF]);
}

#[test]
fn refuses_animated_png_and_webp() {
    assert_eq!(decode(&apng(16, 16)), Err(Refusal::Animated));
    assert_eq!(decode(&animated_webp(4, 4)), Err(Refusal::Animated));
}

#[test]
fn refuses_cmyk_jpeg_from_its_frame_header() {
    assert_eq!(jpeg::components(&jpeg_rgb(16, 16)), Some(3));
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
        Refusal::TooLargeDecoded,
        Refusal::Unreadable,
    ];
    for refusal in all {
        let text = refusal.to_string();
        assert_ne!(text, "");
        assert!(!text.contains(['/', '\\', '.']), "{text}");
    }
}
