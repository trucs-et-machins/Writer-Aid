//! Colour profiles: kept when RGB and at most 1 MiB, dropped otherwise, and never a failure.

use super::super::clean::ingest;
use super::super::decode::Format;
use super::super::metadata::read;
use super::build::png_info;
use super::clean_build::{
    Extras, gray_or_rgb_profile, jpeg_markers, jpeg_with_extras, png_kinds, png_with_chunks_at,
    rgb_profile, webp_extended,
};
use jpeg_encoder::ColorType as JpegColor;
use png::{BitDepth, ColorType as PngColor, Info};
use std::borrow::Cow;

const ONE_MIB: usize = 1024 * 1024;

fn png_with_profile(profile: Vec<u8>) -> Vec<u8> {
    let mut info = Info::with_size(16, 16);
    info.color_type = PngColor::Rgb;
    info.bit_depth = BitDepth::Eight;
    info.icc_profile = Some(Cow::Owned(profile));
    png_info(info, &super::clean_build::coordinates(16, 16))
}

#[test]
fn a_png_profile_is_kept_byte_for_byte() {
    let profile = rgb_profile(4096);
    let clean = ingest(png_with_profile(profile.clone())).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Png)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_jpeg_profile_is_kept_byte_for_byte() {
    let profile = rgb_profile(4096);
    let extras = Extras {
        icc: Some(&profile),
        ..Extras::default()
    };
    let input = jpeg_with_extras(16, 16, JpegColor::Rgb, &[7; 16 * 16 * 3], &extras);
    let clean = ingest(input).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Jpeg)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_webp_profile_moves_to_the_png_output() {
    let profile = rgb_profile(4096);
    let clean = ingest(webp_extended(16, 16, Some(&profile), None, None)).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Png)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_jpeg_profile_of_exactly_one_mib_is_kept() {
    let profile = rgb_profile(ONE_MIB);
    let extras = Extras {
        icc: Some(&profile),
        ..Extras::default()
    };
    let input = jpeg_with_extras(16, 16, JpegColor::Rgb, &[7; 16 * 16 * 3], &extras);
    let clean = ingest(input).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Jpeg)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_profile_over_one_mib_is_dropped_and_the_picture_still_accepted() {
    let profile = rgb_profile(ONE_MIB + 1);
    let extras = Extras {
        icc: Some(&profile),
        ..Extras::default()
    };
    let jpeg = jpeg_with_extras(16, 16, JpegColor::Rgb, &[7; 16 * 16 * 3], &extras);
    let clean = ingest(jpeg).expect("accepted");
    assert_eq!(read(&clean.bytes, Format::Jpeg).profile, None);
    assert!(!jpeg_markers(&clean.bytes).contains(&0xE2));
    let png = ingest(png_with_profile(rgb_profile(ONE_MIB + 1))).expect("accepted");
    assert!(!png_kinds(&png.bytes).contains(b"iCCP"));
}

#[test]
fn a_grey_profile_in_a_png_is_dropped() {
    let clean = ingest(png_with_profile(gray_or_rgb_profile(3000, *b"GRAY"))).expect("accepted");
    assert!(!png_kinds(&clean.bytes).contains(b"iCCP"));
}

#[test]
fn a_profile_of_ten_bytes_is_dropped_though_it_says_rgb() {
    let extras = Extras {
        icc: Some(b"0123456789RGB "),
        ..Extras::default()
    };
    let input = jpeg_with_extras(16, 16, JpegColor::Rgb, &[7; 16 * 16 * 3], &extras);
    let clean = ingest(input).expect("accepted");
    assert_eq!(read(&clean.bytes, Format::Jpeg).profile, None);
}

#[test]
fn a_damaged_png_profile_is_dropped_and_the_picture_accepted() {
    let clean = ingest(png_with_chunks_at(
        16,
        16,
        &[(b"iCCP", b"junk\0\0not deflate")],
    ))
    .expect("accepted");
    assert!(!png_kinds(&clean.bytes).contains(b"iCCP"));
}

#[test]
fn a_png_profile_of_exactly_one_mib_is_kept() {
    let profile = rgb_profile(ONE_MIB);
    let clean = ingest(png_with_profile(profile.clone())).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Png)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_png_profile_just_under_one_mib_is_kept() {
    let profile = rgb_profile(ONE_MIB - 576);
    let clean = ingest(png_with_profile(profile.clone())).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Png)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_jpeg_profile_just_under_one_mib_is_kept() {
    let profile = rgb_profile(ONE_MIB - 576);
    let extras = Extras {
        icc: Some(&profile),
        ..Extras::default()
    };
    let input = jpeg_with_extras(16, 16, JpegColor::Rgb, &[7; 16 * 16 * 3], &extras);
    let clean = ingest(input).expect("accepted");
    assert_eq!(
        read(&clean.bytes, Format::Jpeg)
            .profile
            .map(|kept| kept.to_vec()),
        Some(profile)
    );
}

#[test]
fn a_zlib_bomb_profile_of_about_one_gigabyte_is_dropped_and_the_picture_accepted() {
    let mut body = b"p\0\0".to_vec();
    body.extend(super::deflate::zlib_zeros(4_000_000));
    let clean = ingest(png_with_chunks_at(16, 16, &[(b"iCCP", &body)])).expect("accepted");
    assert!(!png_kinds(&clean.bytes).contains(b"iCCP"));
    assert_eq!((clean.width, clean.height), (16, 16));
}
